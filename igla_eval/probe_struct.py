#!/usr/bin/env python3
"""Sweep structural forward variants with FP32 master weights.
Find the variant whose loss drops from ~7.9 toward ~2.47."""
import sys, numpy as np, torch, torch.nn.functional as F
torch.set_num_threads(1)
sys.path.insert(0, '/Users/playom/t27/igla_eval')
from igla_inference import Config, load_model

cfg = Config(device='cpu', micro=1, seq_len=64); cfg.use_ternary = False
_, ckpt = load_model(cfg, '/Users/playom/igla-train25m-resume/ckpt.pt')
sd = ckpt['model']

raw = open('/Users/playom/igla-train25m-resume/data/val/tasks.bin','rb').read()
n = 24 * 64
arr = np.frombuffer(raw[:n], dtype=np.uint8).astype(np.int64)
x = torch.from_numpy(arr).view(1, n); X, Y = x[:, :-1], x[:, 1:]

def rmsn(v, w, eps=1e-6, scale=True):
    r = v.pow(2).mean(-1, keepdim=True).add(eps).sqrt()
    return (v / r) * w if scale else v / r

def fwd(head_split='h_d', swiglu='gu', scale_q=True, final_norm=True,
        attn_scale=None, norm_eps=1e-6, scale_norm=True):
    B, T = X.shape
    xs = sd['wte.weight'][X]
    for i in range(8):
        p = f'blocks.{i}.'
        h = rmsn(xs, sd[p+'n1.weight'], norm_eps, scale_norm)
        q = F.linear(h, sd[p+'attn.q.weight']); k = F.linear(h, sd[p+'attn.k.weight'])
        v = F.linear(h, sd[p+'attn.v.weight'])
        if head_split == 'h_d':
            qh = q.view(B, T, 3, 128).transpose(1, 2)
        else:  # d_h split (heads interleaved)
            qh = q.view(B, T, 128, 3).transpose(1, 2).transpose(2, 3)
        kh = k.view(B, T, 1, 128).transpose(1, 2)
        vh = v.view(B, T, 1, 128).transpose(1, 2)
        sc = (1.0/np.sqrt(128)) if attn_scale is None else attn_scale
        y = F.scaled_dot_product_attention(qh, kh, vh, is_causal=True, enable_gqa=True,
                                           scale=(1.0/np.sqrt(128)) if scale_q else 1.0)
        y = y.transpose(1, 2).reshape(B, T, 384)
        xs = xs + F.linear(y, sd[p+'attn.o.weight'])
        h2 = rmsn(xs, sd[p+'n2.weight'], norm_eps, scale_norm)
        g = F.linear(h2, sd[p+'mlp.gate.weight']); u = F.linear(h2, sd[p+'mlp.up.weight'])
        h3 = F.silu(g) * u if swiglu == 'gu' else F.silu(u) * g
        xs = xs + F.linear(h3, sd[p+'mlp.down.weight'])
    if final_norm:
        xs = rmsn(xs, sd['norm.weight'], norm_eps, scale_norm)
    return xs @ sd['wte.weight'].T

def loss_of(**kw):
    lg = fwd(**kw)
    return F.cross_entropy(lg.reshape(-1, 256), Y.reshape(-1)).item()

print('%-40s %8s' % ('variant', 'loss'))
base = loss_of()
print('%-40s %8.4f' % ('baseline pre-norm', base))
print('%-40s %8.4f' % ('swiglu silu(up)*gate', loss_of(swiglu='ug')))
print('%-40s %8.4f' % ('no final norm', loss_of(final_norm=False)))
print('%-40s %8.4f' % ('no q rescale (scale=1)', loss_of(scale_q=False)))
print('%-40s %8.4f' % ('norm eps=1e-5', loss_of(norm_eps=1e-5)))
print('%-40s %8.4f' % ('norm no weight scale', loss_of(scale_norm=False)))
