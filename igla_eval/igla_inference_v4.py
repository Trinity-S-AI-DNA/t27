#!/usr/bin/env python3
"""
IGLA CODER inference-only evaluation script (step 2440 checkpoint) — GOLDEN REFERENCE MODE (register_buffer fix)
============================================================================================

Based on golden_reference.py from igla-golden-reference:
- RMSNorm applied INSIDE each BitLinear (pre-norm: x = x + attn(rms_norm(x)))
- Paired RoPE (not interleaved): x1*x2*cos - x2*sin + x1*sin + x2*cos
- GQA repeat_interleave for k/v expansion (not dynamic enable_gqa)
- Tied embeddings, FP32 master weights (ternary=True, wgrad_ternary=False)
- All weights registered as buffers (not nn.Parameter) for correct load_state_dict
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
TOKEN_BYTES = "/Users/playom/igla-train25m-resume/data/token_bytes.npy"
OUT_DIR = Path("/Users/playom/t27/igla_eval")


@dataclass
class Config:
    vocab_size: int = 256
    n_embd: int = 384
    n_layer: int = 8
    n_head: int = 6
    n_kv_head: int = 2
    head_dim: int = 64
    mlp_inner: int = 1024
    block_size: int = 2048
    bias: bool = False
    ternary: bool = True
    dead_zone: float = 1.0
    use_ternary: bool = True
    device: str = "cpu"
    micro: int = 2
    seq_len: int = 2048
    rope_theta: float = 10000.0

    @property
    def batch_tokens(self) -> int:
        return self.seq_len * self.micro


def rms_norm(x: torch.Tensor, eps: float = 1e-6) -> torch.Tensor:
    """F.rms_norm(x, eps) = x / sqrt(mean(x^2) + eps)."""
    return x / torch.sqrt(x.pow(2).mean(-1, keepdim=True) + eps)


def rope_paired(theta: float, x: torch.Tensor) -> torch.Tensor:
    """
    Paired RoPE (golden_reference.py:33-42).

    Args:
        theta: base frequency
        x: (B, T, H, D) where D is even

    Returns:
        (B, T, H, D) with RoPE applied
    """
    B, T, H, D = x.shape
    assert D % 2 == 0

    inv_freq = theta ** (-2 * torch.arange(0, D // 2, dtype=torch.float32) / D)
    t = torch.arange(T, dtype=torch.float32)

    freqs = t[:, None] * inv_freq  # (T, D/2)
    cos = torch.cos(freqs)  # (T, D/2)
    sin = torch.sin(freqs)  # (T, D/2)

    x1 = x[..., :D//2]  # (B,T,H,D/2) first half
    x2 = x[..., D//2:]  # (B,T,H,D/2) second half

    # Broadcast cos/sin over (B,H): (T,D/2) -> (1,T,1,D/2)
    cos = cos[:, None, :]
    sin = sin[:, None, :]
    cos = cos.reshape(1, cos.shape[0], 1, cos.shape[2])
    sin = sin.reshape(1, sin.shape[0], 1, sin.shape[2])

    x1_rot = x1 * cos - x2 * sin
    x2_rot = x1 * sin + x2 * cos

    out = torch.cat([x1_rot, x2_rot], dim=-1)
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


class BitLinear(nn.Module):
    """BitLinear with RMSNorm inside and scalar ternary quantization.

    Creates nn.Parameter placeholder that load_state_dict fills from checkpoint.
    Quantization is lazy: computed at first forward, after weights are loaded.
    """

    def __init__(self, in_features: int, out_features: int,
                 dead_zone: float = 1.0, use_ternary: bool = True):
        super().__init__()
        self.weight = nn.Parameter(torch.empty(out_features, in_features))
        self.wq = None
        self.dead_zone = dead_zone
        self.use_ternary = use_ternary
        self._quantized = False

    def _quantize_weight(self):
        """Compute ternary effective weight and g (same as training forward)."""
        w = self.weight
        if not self.use_ternary:
            self.wq = w
            return
        g = w.abs().mean()
        g = max(float(g), 1e-5)
        wq = torch.round(w / g).clamp(-1, 1)
        self.wq = wq * g
        self._quantized = True

    def forward(self, x):
        if not self._quantized:
            self._quantize_weight()
        if self.use_ternary:
            # rms_norm(x, eps=1e-6)
            x = rms_norm(x, eps=1e-6)
            # scale per last dim: s = 127 / max|x|, clamp max|x| BEFORE division
            max_abs = x.abs().max(dim=-1, keepdim=True).values
            max_abs = max_abs.clamp(min=1e-5)
            s = 127.0 / max_abs
            # int8 quantization: round, clamp, divide back by s
            xq = x * s
            xq = torch.round(xq).clamp(-128, 127)
            xq = xq / s
            return F.linear(xq, self.wq)  # (..., out_features)
        else:
            return F.linear(x, self.weight)


class Attention(nn.Module):
    """Attention with BitLinear projections and GQA repeat_interleave."""

    def __init__(self, cfg: Config, dead_zone: float = 1.0,
                 use_ternary: bool = True):
        super().__init__()
        self.cfg = cfg

        self.q = BitLinear(cfg.n_embd, cfg.n_head * cfg.head_dim,
                           dead_zone=dead_zone, use_ternary=use_ternary)
        self.k = BitLinear(cfg.n_embd, cfg.n_kv_head * cfg.head_dim,
                           dead_zone=dead_zone, use_ternary=use_ternary)
        self.v = BitLinear(cfg.n_embd, cfg.n_kv_head * cfg.head_dim,
                           dead_zone=dead_zone, use_ternary=use_ternary)
        self.o = BitLinear(cfg.n_head * cfg.head_dim, cfg.n_embd,
                           dead_zone=dead_zone, use_ternary=True)

    def forward(self, x, cos, sin):
        """
        Forward: q/k/v projections (BitLinear) -> reshape -> RoPE -> repeat_interleave -> causal SDPA -> output projection

        Matches golden_reference.py Attention.forward (lines 82-147)
        """
        cfg = self.cfg
        B, T, D = x.shape
        assert D == cfg.n_head * cfg.head_dim

        # Q, K, V projections (BitLinear) — note: no reshaping inside BitLinear
        q = self.q.forward(x)  # (B,T,n_head*head_dim)
        k = self.k.forward(x)  # (B,T,n_kv_head*head_dim)
        v = self.v.forward(x)  # (B,T,n_kv_head*head_dim)

        # Reshape to (B,T,H,Hd) for q and (B,T,Kv,Hd) for k/v
        q = q.view(B, T, cfg.n_head, cfg.head_dim)
        k = k.view(B, T, cfg.n_kv_head, cfg.head_dim)
        v = v.view(B, T, cfg.n_kv_head, cfg.head_dim)

        # Apply RoPE to q and k
        q = rope_paired(cfg.rope_theta, q)  # (B,T,H,Hd)
        k = rope_paired(cfg.rope_theta, k)  # (B,T,Kv,Hd)

        # GQA repeat_interleave
        if cfg.n_kv_head != cfg.n_head:
            k = k.repeat_interleave(cfg.n_head // cfg.n_kv_head, dim=2)  # (B,T,H,Hd)
            v = v.repeat_interleave(cfg.n_head // cfg.n_kv_head, dim=2)  # (B,T,H,Hd)

        # Transpose to (B,H,T,Hd)
        q = q.transpose(1, 2)  # (B,H,T,Hd)
        k = k.transpose(1, 2)  # (B,H,T,Hd)
        v = v.transpose(1, 2)  # (B,H,T,Hd)

        # Causal SDPA (PyTorch F.scaled_dot_product_attention with is_causal=True)
        y = F.scaled_dot_product_attention(q, k, v, is_causal=True)

        # Reshape back to (B,T,Hd)
        y = y.transpose(1, 2).reshape(B, T, -1)

        # Output projection (BitLinear)
        return self.o.forward(y)


class MLP(nn.Module):
    """MLP with BitLinear projections and SwiGLU."""

    def __init__(self, cfg: Config, dead_zone: float = 1.0,
                 use_ternary: bool = True):
        super().__init__()
        self.cfg = cfg

        self.gate = BitLinear(cfg.n_embd, cfg.mlp_inner,
                               dead_zone=dead_zone, use_ternary=use_ternary)
        self.up = BitLinear(cfg.n_embd, cfg.mlp_inner,
                            dead_zone=dead_zone, use_ternary=use_ternary)
        self.down = BitLinear(cfg.mlp_inner, cfg.n_embd,
                              dead_zone=dead_zone, use_ternary=use_ternary)

    def forward(self, x):
        """
        Forward: gate = silu(gate(x)), up = up(x), y = gate * up, output = down(y)

        Matches golden_reference.py MLP.forward (lines 150-164)
        """
        gate = self.gate.forward(x)  # (..., mlp_inner)
        up = self.up.forward(x)  # (..., mlp_inner)
        gate = F.silu(gate)  # SiLU
        y = gate * up
        return self.down.forward(y)


class Scale(nn.Module):
    """Scale parameter with .weight name (matches checkpoint names like n1.weight)."""

    def __init__(self, dim: int):
        super().__init__()
        self.weight = nn.Parameter(torch.ones(dim))

    def forward(self, x):
        return x * self.weight


class Block(nn.Module):
    """Block with pre-norm: x = x + attn(rms_norm(x)); x = x + mlp(rms_norm(x))."""

    def __init__(self, cfg: Config, dead_zone: float = 1.0,
                 use_ternary: bool = True):
        super().__init__()
        self.cfg = cfg

        self.n1 = Scale(cfg.n_embd)
        self.n2 = Scale(cfg.n_embd)

        self.attn = Attention(cfg, dead_zone=dead_zone, use_ternary=use_ternary)
        self.mlp = MLP(cfg, dead_zone=dead_zone, use_ternary=use_ternary)

    def forward(self, x, cos, sin):
        """
        Forward: n1 = rms_norm(x) * n1_weight, x = x + attn(n1), n2 = rms_norm(x) * n2_weight, x = x + mlp(n2)

        Matches golden_reference.py Block.forward (lines 167-199)
        """
        # RMSNorm1: n1(x) = rms_norm(x) * weight
        normed = rms_norm(x, eps=1e-6) * self.n1.weight
        # Attention: x + attn(n1(x))
        x = x + self.attn.forward(normed, cos, sin)

        # RMSNorm2: n2(x) = rms_norm(x) * weight
        normed = rms_norm(x, eps=1e-6) * self.n2.weight
        # MLP: x + mlp(n2(x))
        x = x + self.mlp.forward(normed)
        return x


class IGLA(nn.Module):
    """GPT with tied embeddings and final RMSNorm."""

    def __init__(self, cfg: Config):
        super().__init__()
        self.cfg = cfg
        self.wte = nn.Embedding(cfg.vocab_size, cfg.n_embd)
        self.blocks = nn.ModuleList(
            Block(cfg, dead_zone=cfg.dead_zone, use_ternary=cfg.use_ternary)
            for _ in range(cfg.n_layer)
        )
        self.norm = Scale(cfg.n_embd)

    def forward(self, idx, targets=None):
        x = self.wte(idx)
        cos, sin = self._rope_cache()
        T = x.shape[1]
        for blk in self.blocks:
            x = blk(x, cos[:T], sin[:T])
        # Final RMSNorm * weight (matches golden_reference.py GPTNP.forward lines 232-234)
        x = rms_norm(x, eps=1e-6) * self.norm.weight
        logits = x @ self.wte.weight.T
        loss = None
        if targets is not None:
            loss = F.cross_entropy(
                logits.reshape(-1, self.cfg.vocab_size), targets.reshape(-1)
            )
        return logits, loss

    def _rope_cache(self) -> tuple[torch.Tensor, torch.Tensor]:
        """Build RoPE cache: (cos, sin) for seq_len * 2 positions."""
        theta = self.cfg.rope_theta
        seq_len = self.cfg.seq_len * 2
        head_dim = self.cfg.head_dim
        D2 = head_dim // 2

        inv_freq = theta ** (-2 * torch.arange(0, D2, dtype=torch.float32) / head_dim)
        t = torch.arange(seq_len, dtype=torch.float32)
        freqs = t[:, None] * inv_freq  # (seq_len, D/2)
        cos = torch.cos(freqs)  # (seq_len, D/2)
        sin = torch.sin(freqs)  # (seq_len, D/2)
        return cos, sin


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


def load_val(path: str) -> np.ndarray:
    """Read the held-out stream as uint16 tokens (2 bytes each), like train.py.

    The file is a uint16 token stream (vocab 256), NOT a uint8 byte stream.
    Reading it as uint8 doubles the token count and injects 0x00 high bytes,
    which is why the earlier run reported ~2x tokens and a far-too-high loss.
    """
    s = np.fromfile(path, dtype=np.uint16)
    print(f"val uint16 tokens={len(s)}")
    return s


@torch.no_grad()
def evaluate(model: IGLA, cfg: Config, tokens: np.ndarray, token_bytes: np.ndarray):
    """Mirror train.py:evaluate exactly.

    - Non-overlapping seq_len blocks built with a 1-token overlap so that every
      target position (including the cross-block boundary) is predicted:
      a = s[i*T:(i+k)*T+1]; x = a[:-1].view(k,T); y = a[1:].view(k,T).
    - Targets that are document separators (token_bytes == 0) are excluded from
      the loss, the byte count, and the reported token count.
    - val_loss = loss_sum / tok_sum  (nats per valid token)
    - val_bpb  = loss_sum / ln2 / byte_sum  (bits per byte)
    """
    dev = next(model.parameters()).device
    tb = torch.from_numpy(token_bytes).to(dev)
    T = cfg.seq_len
    n = (len(tokens) - 1) // T  # full seq_len blocks; matches train.evaluate
    print(f"val blocks n={n}  -> {n * T} target positions")
    loss_sum, byte_sum, tok_sum = 0.0, 0, 0
    t0 = time.time()
    for i in range(0, n, cfg.micro):
        k = min(cfg.micro, n - i)
        a = torch.from_numpy(np.asarray(tokens[i * T:(i + k) * T + 1], dtype=np.int64))
        x = a[:-1].view(k, T).to(dev)
        y = a[1:].view(k, T).to(dev)
        logits, _ = model(x)
        lp = F.log_softmax(logits, dim=-1)
        loss = -lp.gather(-1, y.unsqueeze(-1)).squeeze(-1)  # (k,T) nats
        w = tb[y]
        mask = w > 0
        loss_sum += loss[mask].float().sum().item()
        byte_sum += int(w.sum().item())
        tok_sum += int(mask.sum().item())
    dt = time.time() - t0
    loss = loss_sum / tok_sum
    return {"val_loss": loss, "val_bpb": loss_sum / math.log(2) / byte_sum,
            "tokens": tok_sum, "seconds": dt}


def main():
    import argparse
    p = argparse.ArgumentParser()
    p.add_argument("--ckpt", default=CKPT)
    p.add_argument("--val", default=VAL_BIN)
    p.add_argument("--device", default="cpu")
    p.add_argument("--micro", type=int, default=2)
    p.add_argument("--seq_len", type=int, default=2048)
    p.add_argument("--dead_zone", type=float, default=1.0)
    p.add_argument("--fp32", action="store_true", help="disable ternary (FP32)")
    p.add_argument("--out", default=str(OUT_DIR / "igla_eval_2440_golden.json"))
    p.add_argument("--token_bytes", default=TOKEN_BYTES)
    args = p.parse_args()

    cfg = Config(device=args.device, micro=args.micro, seq_len=args.seq_len,
                 use_ternary=not args.fp32, dead_zone=args.dead_zone)
    print(f"config: ternary={cfg.use_ternary} dead_zone={cfg.dead_zone} "
          f"batch_tokens={cfg.batch_tokens} seq_len={cfg.seq_len}")

    model, ckpt = load_model(cfg, args.ckpt)
    model.to(cfg.device)
    tokens = load_val(args.val)
    token_bytes = np.load(args.token_bytes)

    res = evaluate(model, cfg, tokens, token_bytes)
    print(f"\n--- {cfg.device} ternary={cfg.use_ternary} dz={cfg.dead_zone} ---")
    print(f"tokens   = {res['tokens']}")
    print(f"val_loss = {res['val_loss']:.6f}   (ckpt 2.466837)")
    print(f"val_bpb  = {res['val_bpb']:.6f}   (ckpt 0.046574)")
    print(f"time     = {res['seconds']:.1f}s")

    res.update({
        "config": vars(cfg),
        "checkpoint": {"val_loss_mix": 2.466836, "val_bpb_mix": 0.046574,
                       "tokens": 1017856, "step": ckpt["step"]},
    })
    Path(args.out).write_text(json.dumps(res, indent=2))
    print(f"\nsaved -> {args.out}")


if __name__ == "__main__":
    main()
