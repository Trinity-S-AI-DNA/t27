#!/usr/bin/env python3
"""Debug FP32 forward pass step by step."""

import torch
import torch.nn as nn
import torch.nn.functional as F
from pathlib import Path

from igla_inference_v2 import Config, IGLA, RMSNorm

CKPT = "/Users/playom/igla-train25m-resume/ckpt.pt"

def load_val(path: str, seq_len: int, n_sequences: int):
    raw = Path(path).read_bytes()
    n = (len(raw) // seq_len) * seq_len
    arr = torch.from_numpy(torch.frombuffer(raw[:n], dtype=torch.uint8).numpy()).long()
    return arr[:n_sequences * seq_len].view(-1, seq_len)


cfg = Config(use_ternary=False)
ckpt = torch.load(CKPT, map_location="cpu")
model = IGLA(cfg)
model.load_state_dict(ckpt["model"], strict=True)
model.eval()

# Load tiny batch
tokens = load_val("/Users/playom/igla-train25m-resume/data/val/tasks.bin", cfg.seq_len, n_sequences=1)
print(f"tokens shape: {tokens.shape}")
print(f"tokens sample (first 50): {tokens[0, :50].tolist()}")

x = tokens[:cfg.seq_len]
x, y = x[:, :-1], x[:, 1:]

print(f"\n=== Forward pass ===")
x = model.wte(x)
print(f"After embedding: {x.shape}, mean={x.mean().item():.6f}, std={x.std().item():.6f}, min={x.min().item():.6f}, max={x.max().item():.6f}")

for i, blk in enumerate(model.blocks):
    print(f"\n=== Block {i} ===")
    x_before = x.clone()
    x = blk(x)
    print(f"After block: mean={x.mean().item():.6f}, std={x.std().item():.6f}, diff={((x - x_before)**2).mean().item():.6f}")

x = model.norm(x)
print(f"\n=== After final norm ===")
print(f"mean={x.mean().item():.6f}, std={x.std().item():.6f}")

logits = x @ model.wte.weight.T
print(f"\n=== After final projection ===")
print(f"logits shape: {logits.shape}")
print(f"logits sample (first 5 tokens): {logits[0, :5]}")

loss = F.cross_entropy(logits.reshape(-1, cfg.vocab_size), y.reshape(-1))
print(f"\n=== Final loss: {loss.item():.6f} nats ({loss.item()/F.log(2):.6f} bpb) ===")
