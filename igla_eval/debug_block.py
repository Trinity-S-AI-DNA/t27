#!/usr/bin/env python3
"""Trace through one block step by step to find the explosion."""

import torch
import torch.nn.functional as F
import numpy as np
from pathlib import Path

from igla_inference_v2 import Config, IGLA, RMSNorm, rope

CKPT = "/Users/playom/igla-train25m-resume/ckpt.pt"

cfg = Config(use_ternary=False)
ckpt = torch.load(CKPT, map_location="cpu")
model = IGLA(cfg)
model.load_state_dict(ckpt["model"], strict=True)
model.eval()

# Small batch
def load_val(path: str, seq_len: int):
    raw = Path(path).read_bytes()
    n = (len(raw) // seq_len) * seq_len
    arr = np.frombuffer(raw[:n], dtype=np.uint8).astype(np.int64)
    return torch.from_numpy(arr)[:seq_len].unsqueeze(0)

tokens = load_val("/Users/playom/igla-train25m-resume/data/val/tasks.bin", cfg.seq_len)
x = tokens[:1]
x, y = x[:, :-1], x[:, 1:]

print(f"Input tokens shape: {x.shape}")

# Embedding
x_emb = model.wte(x)
print(f"\n1. After embedding: shape={x_emb.shape}, mean={x_emb.mean().item():.6f}, std={x_emb.std().item():.6f}")

# Block 0 step by step
blk = model.blocks[0]

# n1 before attn
n1_out = blk.n1(x_emb)
print(f"\n2. After n1 (RMSNorm): mean={n1_out.mean().item():.6f}, std={n1_out.std().item():.6f}")

# Attention Q
q_w = blk.attn.q.weight
q = F.linear(n1_out, q_w)
print(f"\n3. After Q proj: shape={q.shape}, mean={q.mean().item():.6f}, std={q.std().item():.6f}")

q = q.view(1, 2047, 6, 64).transpose(1, 2)
print(f"4. Q reshaped: shape={q.shape}, mean={q.mean().item():.6f}, std={q.std().item():.6f}")

# RoPE on Q
q_rope = rope(cfg.rope_theta, q)
print(f"5. After RoPE Q: mean={q_rope.mean().item():.6f}, std={q_rope.std().item():.6f}")

# Attention K
k_w = blk.attn.k.weight
k = F.linear(n1_out, k_w)
k = k.view(1, 2047, 2, 64).transpose(1, 2)
k_rope = rope(cfg.rope_theta, k)
print(f"6. K after RoPE: shape={k_rope.shape}, mean={k_rope.mean().item():.6f}, std={k_rope.std().item():.6f}")

# Attention V
v_w = blk.attn.v.weight
v = F.linear(n1_out, v_w)
v = v.view(1, 2047, 2, 64).transpose(1, 2)
print(f"7. V shape: {v.shape}, mean={v.mean().item():.6f}, std={v.std().item():.6f}")

# SDPA
y = F.scaled_dot_product_attention(q_rope, k_rope, v, is_causal=True, enable_gqa=True)
print(f"8. After SDPA: shape={y.shape}, mean={y.mean().item():.6f}, std={y.std().item():.6f}")

y = y.transpose(1, 2).reshape(1, 2047, 384)
print(f"9. After reshape: shape={y.shape}, mean={y.mean().item():.6f}, std={y.std().item():.6f}")

# Output projection
o_w = blk.attn.o.weight
o = F.linear(y, o_w)
print(f"10. After O proj: mean={o.mean().item():.6f}, std={o.std().item():.6f}")

# Residual
x_after_attn = x_emb + o
print(f"11. After residual (x + attn): mean={x_after_attn.mean().item():.6f}, std={x_after_attn.std().item():.6f}")

# MLP path
n2_out = blk.n2(x_after_attn)
print(f"\n12. After n2: mean={n2_out.mean().item():.6f}, std={n2_out.std().item():.6f}")

g_w = blk.mlp.gate.weight
u_w = blk.mlp.up.weight
g = F.linear(n2_out, g_w)
u = F.linear(n2_out, u_w)
print(f"13. Gate: mean={g.mean().item():.6f}, std={g.std().item():.6f}, max={g.max().item():.6f}, min={g.min().item():.6f}")
print(f"    Up:   mean={u.mean().item():.6f}, std={u.std().item():.6f}, max={u.max().item():.6f}, min={u.min().item():.6f}")

h = F.silu(g) * u
print(f"14. SwiGLU: mean={h.mean().item():.6f}, std={h.std().item():.6f}")

down_w = blk.mlp.down.weight
mlp_out = F.linear(h, down_w)
print(f"15. MLP down: mean={mlp_out.mean().item():.6f}, std={mlp_out.std().item():.6f}")

x_final = x_after_attn + mlp_out
print(f"\n16. Final block output: mean={x_final.mean().item():.6f}, std={x_final.std().item():.6f}")
