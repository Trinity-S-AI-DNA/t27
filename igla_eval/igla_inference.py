#!/usr/bin/env python3
"""
IGLA CODER inference-only evaluation script  (step 2440 checkpoint)
===================================================================

Reproduces checkpoint metrics WITHOUT training code:
  Expected: val_loss_mix ≈ 2.46684, val_bpb_mix ≈ 0.04657

Architecture (recovered from checkpoint keys, NOT from any training repo):
  - Byte-level GPT, vocab 256, NO lm_head -> tied head (logits = x @ wte.T)
  - hidden 384, 8 blocks, final RMSNorm (weight only, no bias)
  - MQA: n_head=3, head_dim=128, n_kv_head=1  (q:(384,384), k/v:(128,384))
  - pre-norm blocks: x = x + attn(rms1(x)); x = x + mlp(rms2(x))
  - SwiGLU mlp: down( silu(up(x)) * gate(x) ), inner 1024
  - No biases anywhere.
  - ternary=True, wgrad_ternary=False  ->  FP32 master weights stored,
    ternary quantization applied at FORWARD time:
        W_eff = alpha_row * ternarize(W_master)
    where ternarize(w) = sign(w) outside a dead zone, 0 inside.
  - lin8='' , lin8_scale=False  ->  no int8 linear path, plain FP32 matmul.

Data: raw UTF-16LE bytes (no BOM), each byte is one token (vocab 256).
      Every ASCII char has a 0x00 high byte -> the high byte is nearly free
      to predict, which is why per-byte bpb looks ~2x better than per-symbol.
"""

import json
import math
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Optional

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

CKPT = "/Users/playom/igla-train25m-resume/ckpt.pt"
VAL_BIN = "/Users/playom/igla-train25m-resume/data/val/tasks.bin"
MANIFEST = "/Users/playom/igla-train25m-resume/data/manifest.json"
OUT_DIR = Path("/Users/playom/t27/igla_eval")


# --------------------------------------------------------------------------
# Config, recovered from ckpt["run"]
# --------------------------------------------------------------------------
@dataclass
class Config:
    vocab_size: int = 256
    n_embd: int = 384
    n_layer: int = 8
    n_head: int = 3
    n_kv_head: int = 1          # MQA, from k/v shape (128,384)
    head_dim: int = 128
    mlp_inner: int = 1024
    block_size: int = 2048
    bias: bool = False
    ternary: bool = True
    dead_zone: float = 1.0      # |w| < dead_zone*mean|w| -> 0
    use_ternary: bool = True    # ablation switch
    device: str = "cpu"
    micro: int = 2
    seq_len: int = 2048

    @property
    def batch_tokens(self) -> int:
        # ckpt run: batch_tokens 4096 == seq_len * micro
        return self.seq_len * self.micro


# --------------------------------------------------------------------------
# Ternary quantization
# --------------------------------------------------------------------------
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
    alpha = w.abs().mean(dim=1, keepdim=True)   # row scale, keeps magnitude
    return alpha * t


# --------------------------------------------------------------------------
# Modules matching the checkpoint key names exactly
# --------------------------------------------------------------------------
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
        q = F.linear(x, ternary_weight(self.q.weight, cfg))
        k = F.linear(x, ternary_weight(self.k.weight, cfg))
        v = F.linear(x, ternary_weight(self.v.weight, cfg))
        # [B, nh, T, hd] for q;  [B, nkv, T, hd] for k/v  -> broadcast in SDPA
        q = q.view(B, T, cfg.n_head, cfg.head_dim).transpose(1, 2)
        k = k.view(B, T, cfg.n_kv_head, cfg.head_dim).transpose(1, 2)
        v = v.view(B, T, cfg.n_kv_head, cfg.head_dim).transpose(1, 2)
        y = F.scaled_dot_product_attention(q, k, v, is_causal=True, enable_gqa=True)
        y = y.transpose(1, 2).reshape(B, T, cfg.n_head * cfg.head_dim)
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
        h = F.silu(g) * u   # SwiGLU: silu(gate) * up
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
        # tied head, FP32 master embedding (embeddings stay FP32: vocab 256)
        logits = x @ self.wte.weight.T
        loss = None
        if targets is not None:
            loss = F.cross_entropy(
                logits.reshape(-1, self.cfg.vocab_size), targets.reshape(-1)
            )
        return logits, loss


# --------------------------------------------------------------------------
# Checkpoint loading
# --------------------------------------------------------------------------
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


# --------------------------------------------------------------------------
# Data: raw UTF-16LE bytes, each byte = one token
# --------------------------------------------------------------------------
def load_val(path: str, seq_len: int) -> torch.Tensor:
    raw = Path(path).read_bytes()
    n = (len(raw) // seq_len) * seq_len          # drop ragged tail
    print(f"val bytes={len(raw)}  used={n}  dropped={len(raw) - n}")
    # frombuffer avoids building a 2M-element Python list
    arr = np.frombuffer(raw[:n], dtype=np.uint8).astype(np.int64)
    return torch.from_numpy(arr)


def batch_stream(tokens: torch.Tensor, seq_len: int, n_sequences: int):
    """Stream non-overlapping seq_len windows, batched by n_sequences."""
    windows = tokens.view(-1, seq_len)
    for i in range(0, windows.shape[0], n_sequences):
        yield windows[i:i + n_sequences]


# --------------------------------------------------------------------------
# Evaluation
# --------------------------------------------------------------------------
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


# --------------------------------------------------------------------------
# Main
# --------------------------------------------------------------------------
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
    p.add_argument("--out", default=str(OUT_DIR / "results.json"))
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
