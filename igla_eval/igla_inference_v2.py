#!/usr/bin/env python3
"""
IGLA CODER inference-only evaluation script (step 2440 checkpoint) — CORRECTED
==============================================================================

Fixed structural bugs:
- Corrected head config: n_head=6, head_dim=64, n_kv_head=2 (GQA 6→2)
- Added RoPE with θ=10000 (position embeddings)
- RMSNorm uses weight only (no bias)

Architecture (from checkpoint keys):
  - Byte-level GPT, vocab 256, tied head (logits = x @ wte.T)
  - hidden 384, 8 blocks, final RMSNorm
  - Pre-norm blocks: x = x + attn(rms1(x)); x = x + mlp(rms2(x))
  - SwiGLU: down( silu(up(x)) * gate(x) ), inner 1024
  - No biases anywhere
  - ternary=True, wgrad_ternary=False → FP32 master weights stored

Data: raw UTF-16LE bytes, each byte is one token (vocab 256).
"""

import json
import math
import time
from dataclasses import dataclass
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

CKPT = "/Users/playom/igla-train25m-resume/ckpt.pt"
VAL_BIN = "/Users/playom/igla-train25m-resume/data/val/tasks.bin"
MANIFEST = "/Users/playom/igla-train25m-resume/data/manifest.json"
OUT_DIR = Path("/Users/playom/t27/igla_eval")


@dataclass
class Config:
    vocab_size: int = 256
    n_embd: int = 384
    n_layer: int = 8
    n_head: int = 6          # CORRECTED: 6 heads
    n_kv_head: int = 2       # CORRECTED: 2 kv heads (GQA 6→2)
    head_dim: int = 64       # CORRECTED: 64 dim per head
    mlp_inner: int = 1024
    block_size: int = 2048
    bias: bool = False
    ternary: bool = True
    dead_zone: float = 1.0
    use_ternary: bool = True
    device: str = "cpu"
    micro: int = 2
    seq_len: int = 2048
    rope_theta: float = 10000.0  # RoPE base frequency

    @property
    def batch_tokens(self) -> int:
        return self.seq_len * self.micro


def rope(theta: float, x: torch.Tensor) -> torch.Tensor:
    """
    Apply RoPE to each head's query/key embeddings (interleaved / "GPT-NeoX" style).

    Args:
        theta: base frequency (typically 10000)
        x: (B, T, n_head, head_dim) query/key tensor

    Returns:
        (B, T, n_head, head_dim) tensor with RoPE applied.
    """
    B, T, nh, hd = x.shape

    # Frequency for each even-position pair: freq_i = theta^(-2i/d)
    inv_freq = theta ** (-2 * torch.arange(0, hd // 2, dtype=torch.float32) / hd)

    # Position indices
    pos = torch.arange(T, dtype=torch.float32)

    # Outer product: angles[t, i] = pos[t] * inv_freq[i]   -> (T, hd//2)
    angles = torch.outer(pos, inv_freq)

    cos = torch.cos(angles)  # (T, hd//2)
    sin = torch.sin(angles)  # (T, hd//2)

    # Split x into even and odd halves along the last dimension: (B, T, nh, hd//2)
    x_even = x[..., 0::2]
    x_odd = x[..., 1::2]

    # Broadcast cos/sin to (B, T, nh, hd//2)
    cos = cos.view(1, T, 1, -1)
    sin = sin.view(1, T, 1, -1)

    # Apply rotation: [x_even', x_odd'] = [x_even*cos - x_odd*sin, x_even*sin + x_odd*cos]
    x_rot_even = x_even * cos - x_odd * sin
    x_rot_odd = x_even * sin + x_odd * cos

    # Interleave back into original layout
    out = torch.zeros_like(x)
    out[..., 0::2] = x_rot_even
    out[..., 1::2] = x_rot_odd
    return out


def ternarize(w: torch.Tensor, dead_zone: float) -> torch.Tensor:
    """Ternary map {-1,0,+1} with a symmetric dead zone about zero."""
    s = w.sign()
    thr = dead_zone * w.abs().mean()
    return torch.where(w.abs() >= thr, s, torch.zeros_like(w))


def ternary_weight(w: torch.Tensor, cfg: Config) -> torch.Tensor:
    """Effective forward weight: per-output-row scale * ternarized weight."""
    if not cfg.use_ternary:
        return w
    t = ternarize(w, cfg.dead_zone)
    alpha = w.abs().mean(dim=1, keepdim=True)
    return alpha * t


class RMSNorm(nn.Module):
    def __init__(self, n_embd: int):
        super().__init__()
        self.weight = nn.Parameter(torch.ones(n_embd))

    def forward(self, x):
        # RMSNorm: scale each feature dimension by its RMS, then multiply by learned weight
        rms = torch.sqrt(x.pow(2).mean(-1, keepdim=True) + 1e-6)
        return x / rms * self.weight


class Attn(nn.Module):
    def __init__(self, cfg: Config):
        super().__init__()
        self.cfg = cfg
        self.q = nn.Linear(cfg.n_embd, cfg.n_head * cfg.head_dim, bias=False)
        self.k = nn.Linear(cfg.n_embd, cfg.n_kv_head * cfg.head_dim, bias=False)
        self.v = nn.Linear(cfg.n_embd, cfg.n_kv_head * cfg.head_dim, bias=False)
        self.o = nn.Linear(cfg.n_head * cfg.head_dim, cfg.n_embd, bias=False)

    def forward(self, x):
        cfg = self.cfg
        B, T, _ = x.shape

        # Apply ternary quantization to weights
        q = F.linear(x, ternary_weight(self.q.weight, cfg))
        k = F.linear(x, ternary_weight(self.k.weight, cfg))
        v = F.linear(x, ternary_weight(self.v.weight, cfg))

        # Reshape to (B, T, n_head, head_dim) for q and (B, T, n_kv_head, head_dim) for k/v
        q = q.view(B, T, cfg.n_head, cfg.head_dim).transpose(1, 2)  # (B, nh, T, hd)
        k = k.view(B, T, cfg.n_kv_head, cfg.head_dim).transpose(1, 2)  # (B, nkv, T, hd)
        v = v.view(B, T, cfg.n_kv_head, cfg.head_dim).transpose(1, 2)  # (B, nkv, T, hd)

        # Apply RoPE to q and k
        q = rope(cfg.rope_theta, q)
        k = rope(cfg.rope_theta, k)

        # Scaled dot-product attention with causal mask.
        # enable_gqa=True handles n_kv_head != n_head (GQA 6->2) internally.
        y = F.scaled_dot_product_attention(q, k, v, is_causal=True, enable_gqa=True)

        y = y.transpose(1, 2).reshape(B, T, cfg.n_head * cfg.head_dim)

        # Output projection
        return F.linear(y, ternary_weight(self.o.weight, cfg))


class MLP(nn.Module):
    def __init__(self, cfg: Config):
        super().__init__()
        self.cfg = cfg
        self.gate = nn.Linear(cfg.n_embd, cfg.mlp_inner, bias=False)
        self.up = nn.Linear(cfg.n_embd, cfg.mlp_inner, bias=False)
        self.down = nn.Linear(cfg.mlp_inner, cfg.n_embd, bias=False)

    def forward(self, x):
        cfg = self.cfg
        g = F.linear(x, ternary_weight(self.gate.weight, cfg))
        u = F.linear(x, ternary_weight(self.up.weight, cfg))
        h = F.silu(g) * u  # SwiGLU: silu(gate) * up
        return F.linear(h, ternary_weight(self.down.weight, cfg))


class Block(nn.Module):
    def __init__(self, cfg: Config):
        super().__init__()
        self.n1 = RMSNorm(cfg.n_embd)
        self.attn = Attn(cfg)
        self.n2 = RMSNorm(cfg.n_embd)
        self.mlp = MLP(cfg)

    def forward(self, x):
        x = x + self.attn(self.n1(x))
        x = x + self.mlp(self.n2(x))
        return x


class IGLA(nn.Module):
    def __init__(self, cfg: Config):
        super().__init__()
        self.cfg = cfg
        self.wte = nn.Embedding(cfg.vocab_size, cfg.n_embd)
        self.blocks = nn.ModuleList(Block(cfg) for _ in range(cfg.n_layer))
        self.norm = RMSNorm(cfg.n_embd)

    def forward(self, idx, targets=None):
        x = self.wte(idx)
        for blk in self.blocks:
            x = blk(x)
        x = self.norm(x)
        # Tied head, FP32 master embedding
        logits = x @ self.wte.weight.T
        loss = None
        if targets is not None:
            loss = F.cross_entropy(
                logits.reshape(-1, self.cfg.vocab_size), targets.reshape(-1)
            )
        return logits, loss


def load_model(cfg: Config, path: str) -> tuple[IGLA, dict]:
    ckpt = torch.load(path, map_location="cpu")
    run = ckpt["run"]
    print(f"checkpoint step={ckpt['step']}  run={run}")
    print(f"params reported={run['params']}")

    model = IGLA(cfg)
    sd = ckpt["model"]
    missing, unexpected = model.load_state_dict(sd, strict=False)
    print(f"load_state_dict missing={list(missing)} unexpected={list(unexpected)}")
    total = sum(p.numel() for p in model.parameters())
    print(f"loaded params={total}")
    model.eval()
    return model, ckpt


def load_val(path: str, seq_len: int) -> torch.Tensor:
    raw = Path(path).read_bytes()
    n = (len(raw) // seq_len) * seq_len
    print(f"val bytes={len(raw)}  used={n}  dropped={len(raw) - n}")
    arr = np.frombuffer(raw[:n], dtype=np.uint8).astype(np.int64)
    return torch.from_numpy(arr)


def batch_stream(tokens: torch.Tensor, seq_len: int, n_sequences: int):
    """Stream non-overlapping seq_len windows, batched by n_sequences."""
    windows = tokens.view(-1, seq_len)
    for i in range(0, windows.shape[0], n_sequences):
        yield windows[i:i + n_sequences]


@torch.no_grad()
def evaluate(model: IGLA, cfg: Config, tokens: torch.Tensor, bpb: bool = True):
    dev = next(model.parameters()).device
    tokens = tokens.to(dev)
    total_nats = 0.0
    total_tokens = 0
    t0 = time.time()
    for win in batch_stream(tokens, cfg.seq_len, cfg.micro):
        x, y = win[:, :-1], win[:, 1:]
        logits, _ = model(x)
        lp = F.log_softmax(logits, dim=-1)
        nats = -lp.gather(-1, y.unsqueeze(-1)).squeeze(-1)
        total_nats += nats.sum().item()
        total_tokens += y.numel()
    dt = time.time() - t0
    loss = total_nats / total_tokens
    out = {"val_loss": loss, "tokens": total_tokens, "seconds": dt}
    if bpb:
        out["val_bpb"] = loss / math.log(2)
    return out


def main():
    import argparse
    p = argparse.ArgumentParser()
    p.add_argument("--ckpt", default=CKPT)
    p.add_argument("--val", default=VAL_BIN)
    p.add_argument("--device", default="cpu")
    p.add_argument("--micro", type=int, default=2)
    p.add_argument("--seq_len", type=int, default=2048)
    p.add_argument("--fp32", action="store_true", help="ablation: no ternary")
    p.add_argument("--dead_zone", type=float, default=1.0)
    p.add_argument("--out", default=str(OUT_DIR / "igla_eval_2440_ternary.json"))
    args = p.parse_args()

    cfg = Config(device=args.device, micro=args.micro, seq_len=args.seq_len,
                 use_ternary=not args.fp32, dead_zone=args.dead_zone)
    print(f"config: ternary={cfg.use_ternary} dead_zone={cfg.dead_zone} "
          f"batch_tokens={cfg.batch_tokens} seq_len={cfg.seq_len}")

    model, ckpt = load_model(cfg, args.ckpt)
    model.to(cfg.device)
    tokens = load_val(args.val, cfg.seq_len)

    res = evaluate(model, cfg, tokens)
    print(f"\n--- {cfg.device} ternary={cfg.use_ternary} dz={cfg.dead_zone} ---")
    print(f"tokens   = {res['tokens']}")
    print(f"val_loss = {res['val_loss']:.6f}   (ckpt 2.466836)")
    print(f"val_bpb  = {res['val_bpb']:.6f}   (ckpt 0.046570)")
    print(f"time     = {res['seconds']:.1f}s")

    res.update({
        "config": vars(cfg),
        "checkpoint": {"val_loss_mix": 2.466836, "val_bpb_mix": 0.046570,
                       "tokens": 1017856, "step": ckpt["step"]},
    })
    Path(args.out).write_text(json.dumps(res, indent=2))
    print(f"\nsaved -> {args.out}")


if __name__ == "__main__":
    main()
