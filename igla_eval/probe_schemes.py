#!/usr/bin/env python3
"""Fast sweep of ternary weight-reconstruction schemes on a small val sample.
Finds the scheme that gives loss ~2.47. Runs FP32-equivalent forward with
different (alpha, dead_zone) rules for the effective forward weight."""
import sys, math, itertools
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F
torch.set_num_threads(1)
sys.path.insert(0, '/Users/playom/t27/igla_eval')
from igla_inference import Config, load_model

CKPT = '/Users/playom/igla-train25m-resume/ckpt.pt'
VAL  = '/Users/playom/igla-train25m-resume/data/val/tasks.bin'

cfg = Config(device='cpu', micro=1, seq_len=64)
cfg.use_ternary = True
model, ckpt = load_model(cfg, CKPT)
sd = ckpt['model']

# small eval sample: 24 windows of 64 bytes
raw = open(VAL, 'rb').read()
n = 24 * 64
arr = np.frombuffer(raw[:n], dtype=np.uint8).astype(np.int64)
x = torch.from_numpy(arr).view(1, n)
X, Y = x[:, :-1], x[:, 1:]

def tmap(W, dz, mode):
    """Return effective weight for a master weight matrix W (2D)."""
    if mode == 'fp32':
        return W
    if mode == 'row_mean':
        a = W.abs().mean(dim=1, keepdim=True)
    elif mode == 'col_mean':
        a = W.abs().mean(dim=0, keepdim=True)
    elif mode == 'scalar_mean':
        a = W.abs().mean()
    elif mode == 'row_std':
        a = W.pow(2).mean(dim=1, keepdim=True).sqrt()
    elif mode == 'scalar_std':
        a = W.pow(2).mean().sqrt()
    thr = dz * a
    s = W.sign()
    t = torch.where(W.abs() >= thr, s, torch.zeros_like(W))
    return a * t

def embed_eff(W, dz, mode):
    # wte stays FP32 (vocab 256, embeddings are FP32 in training)
    return W

def run(dz, mode, tied_tern=False):
    def lw(name, dz, mode):  # linear weight effective
        return tmap(sd[name], dz, mode)
    B, T = X.shape
    xs = sd['wte.weight'][X]  # [B,T,C] FP32 embedding
    for i in range(8):
        p = f'blocks.{i}.'
        # n1
        def rmsn(v, w):
            rms = v.pow(2).mean(-1, keepdim=True).add(1e-6).sqrt()
            return v / rms * w
        h = rmsn(xs, sd[p+'n1.weight'])
        q = F.linear(h, lw(p+'attn.q.weight', dz, mode))
        k = F.linear(h, lw(p+'attn.k.weight', dz, mode))
        v = F.linear(h, lw(p+'attn.v.weight', dz, mode))
        qh = q.view(B, T, cfg.n_head, cfg.head_dim).transpose(1, 2)
        kh = k.view(B, T, cfg.n_kv_head, cfg.head_dim).transpose(1, 2)
        vh = v.view(B, T, cfg.n_kv_head, cfg.head_dim).transpose(1, 2)
        y = F.scaled_dot_product_attention(qh, kh, vh, is_causal=True, enable_gqa=True)
        y = y.transpose(1, 2).reshape(B, T, cfg.n_head * cfg.head_dim)
        xs = xs + F.linear(y, lw(p+'attn.o.weight', dz, mode))
        h2 = rmsn(xs, sd[p+'n2.weight'])
        g = F.linear(h2, lw(p+'mlp.gate.weight', dz, mode))
        u = F.linear(h2, lw(p+'mlp.up.weight', dz, mode))
        hh = F.silu(g) * u
        xs = xs + F.linear(hh, lw(p+'mlp.down.weight', dz, mode))
    xs = rmsn(xs, sd['norm.weight'])
    logits = xs @ sd['wte.weight'].T
    return F.cross_entropy(logits.reshape(-1, 256), Y.reshape(-1)).item()

print('scheme sweep on 24x64 sample (FP32 embedding, ternary weights)')
print('%-14s %-6s %8s' % ('mode', 'dz', 'loss'))
for mode in ['fp32', 'row_mean', 'col_mean', 'scalar_mean', 'row_std', 'scalar_std']:
    for dz in [0.0, 0.5, 1.0, 1.5, 2.0]:
        if mode == 'fp32':
            dzs = [0]
        else:
            dzs = [dz]
        for d in dzs:
            l = run(d, mode)
            print('%-14s %-6.2f %8.4f' % (mode, d, l))
