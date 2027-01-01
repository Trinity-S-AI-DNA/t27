#!/usr/bin/env python3
"""
IGLA CODER inference-only evaluation script (step 2440 checkpoint) — GOLDEN REFERENCE MODE
========================================================================================

Based on golden_reference.py from igla-golden-reference:
- RMSNorm applied INSIDE each BitLinear (pre-norm: x = x + attn(rms_norm(x)))
- Paired RoPE (not interleaved): x1*x2*cos - x2*sin + x1*sin + x2*cos
- GQA repeat_interleave for k/v expansion (not dynamic enable_gqa)
- Tied embeddings, FP32 master weights (ternary=True, wgrad_ternary=False)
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

    x1 = x[..., 0::2]  # (B,T,H,D/2)
    x2 = x[..., 1::2]  # (B,T,H,D/2)

    x1_rot = x1 * cos - x2 * sin
    x2_rot = x1 * sin + x2 * cos

    out = torch.zeros_like(x)
    out[..., 0::2] = x1_rot
    out[..., 1::2] = x2_rot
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
    """BitLinear with RMSNorm inside and scalar ternary quantization."""

    def __init__(self, in_features: int, out_features: int, weight: torch.Tensor,
                 dead_zone: float = 1.0, use_ternary: bool = True):
        super().__init__()
        # Register as buffer so it appears in state_dict and loads from checkpoint,
        # but is not a trainable parameter (inference only).
        self.register_buffer('weight', weight.clone())
        self.g = None
        self.dead_zone = dead_zone
        self.use_ternary = use_ternary
        self._quantize_weight()

    def _quantize_weight(self):
        """Compute ternary effective weight and g (same as training forward)."""
        w = self.weight
        if not self.use_ternary:
            self.g = 1.0
            return

        g = w.abs().mean()
        g = max(float(g), 1e-5)
        self.g = g
        wq = torch.round(w / g).clamp(-1, 1)
        self.wq = wq * g

    def forward(self, x):
        """
        Forward: rms_norm(x) -> int8 quant -> matmul -> scale by g

        Matches golden_reference.py BitLinear.forward (lines 45-79)
        """
        if self.use_ternary:
            # rms_norm(x, eps=1e-6)
            x = rms_norm(x, eps=1e-6)

            # scale per last dim: s = 127 / max|x|, clamp max|x| BEFORE division
            # (matches PyTorch: x.abs().amax(dim=-1).clamp(min=1e-5), then 127 / that)
            max_abs = x.abs().max(dim=-1, keepdim=True).values
            max_abs = max_abs.clamp(min=1e-5)
            s = 127.0 / max_abs

            # int8 quantization (straight-through form): round, clamp, divide back by s
            xq = x * s
            xq = torch.round(xq).clamp(-128, 127)
            xq = xq / s

            # ternary weight matmul: xq (..., in_features), self.wq (out_features, in_features)
            return F.linear(xq, self.wq)
        else:
            # FP32 mode: just matmul
            return F.linear(x, self.weight)


class Attention(nn.Module):
    """Attention with BitLinear projections and GQA repeat_interleave."""

    def __init__(self, cfg: Config, q_weight: torch.Tensor, k_weight: torch.Tensor,
                 v_weight: torch.Tensor, o_weight: torch.Tensor, dead_zone: float = 1.0,
                 use_ternary: bool = True):
        super().__init__()
        self.cfg = cfg

        # Use fp32 weights for projections (ternary=False inside BitLinear)
        self.q = BitLinear(cfg.n_embd, cfg.n_head * cfg.head_dim, q_weight,
                           dead_zone=1.0, use_ternary=False)
        self.k = BitLinear(cfg.n_embd, cfg.n_kv_head * cfg.head_dim, k_weight,
                           dead_zone=1.0, use_ternary=False)
        self.v = BitLinear(cfg.n_embd, cfg.n_kv_head * cfg.head_dim, v_weight,
                           dead_zone=1.0, use_ternary=False)
        self.o = BitLinear(cfg.n_head * cfg.head_dim, cfg.n_embd, o_weight,
                           dead_zone=dead_zone, use_ternary=use_ternary)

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
        q = q.transpose(0, 2)  # (B,H,T,Hd)
        k = k.transpose(0, 2)  # (B,H,T,Hd)
        v = v.transpose(0, 2)  # (B,H,T,Hd)

        # Causal SDPA (PyTorch F.scaled_dot_product_attention with is_causal=True)
        y = F.scaled_dot_product_attention(q, k, v, is_causal=True)

        # Reshape back to (B,T,Hd)
        y = y.transpose(0, 2).reshape(B, T, -1)

        # Output projection (BitLinear)
        return self.o.forward(y)


class MLP(nn.Module):
    """MLP with BitLinear projections and SwiGLU."""

    def __init__(self, cfg: Config, gate_weight: torch.Tensor, up_weight: torch.Tensor,
                 down_weight: torch.Tensor, dead_zone: float = 1.0, use_ternary: bool = True):
        super().__init__()
        self.cfg = cfg

        # gate and up use FP32 weights, down uses ternary
        self.gate = BitLinear(cfg.n_embd, cfg.mlp_inner, gate_weight,
                              dead_zone=1.0, use_ternary=False)
        self.up = BitLinear(cfg.n_embd, cfg.mlp_inner, up_weight,
                            dead_zone=1.0, use_ternary=False)
        self.down = BitLinear(cfg.mlp_inner, cfg.n_embd, down_weight,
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

    def __init__(self, cfg: Config, n1_weight: torch.Tensor, n2_weight: torch.Tensor,
                 q_weight: torch.Tensor, k_weight: torch.Tensor, v_weight: torch.Tensor,
                 o_weight: torch.Tensor, gate_weight: torch.Tensor, up_weight: torch.Tensor,
                 down_weight: torch.Tensor, dead_zone: float = 1.0, use_ternary: bool = True):
        super().__init__()
        self.cfg = cfg

        # Norms apply as scale: rms_norm(x) * weight (names match checkpoint: n1.weight, n2.weight)
        self.n1 = Scale(cfg.n_embd)
        self.n2 = Scale(cfg.n_embd)

        # Attention and MLP with BitLinear
        self.attn = Attention(cfg, q_weight, k_weight, v_weight, o_weight,
                              dead_zone=1.0, use_ternary=False)  # attention proj FP32
        self.mlp = MLP(cfg, gate_weight, up_weight, down_weight,
                      dead_zone=dead_zone, use_ternary=use_ternary)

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
        # Embedding: vocab_size x n_embd
        self.register_buffer('wte.weight', torch.empty(cfg.vocab_size, cfg.n_embd))
        self.blocks = nn.ModuleList()
        # Final norm scale
        self.register_buffer('norm.weight', torch.ones(cfg.n_embd))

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
    p.add_argument("--dead_zone", type=float, default=1.0)
    p.add_argument("--out", default=str(OUT_DIR / "igla_eval_2440_golden.json"))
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
