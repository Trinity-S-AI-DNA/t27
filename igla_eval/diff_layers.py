#!/usr/bin/env python3
"""Per-layer torch(v4) vs numpy(golden math) activation diff on shared sequences.

Replicates golden_reference.py BitLinearNP/AttentionNP/MLPNP/BlockNP/GPTNP inline
(no model.py dependency), feeds the SAME tokens to v4's torch forward, and prints
the first layer where activations diverge.
"""
import sys, math
import numpy as np
import torch
import torch.nn.functional as F

sys.path.insert(0, "/Users/playom/t27/igla_eval")
import igla_inference_v4 as V4

CKPT = "/Users/playom/igla-train25m-resume/ckpt.pt"
VAL = "/Users/playom/igla-train25m-resume/data/val/tasks.bin"

# ---------- golden numpy primitives ----------
def rms_norm_np(x, eps=1e-6):
    r2 = (x * x).mean(axis=-1, keepdims=True) + eps
    return x / np.sqrt(r2)

def rope_cache_np(seq_len, head_dim, theta):
    inv = theta ** -(np.arange(0, head_dim, 2, dtype=np.float64) / head_dim)
    t = np.arange(seq_len, dtype=np.float64)
    freqs = t[:, None] * inv[None, :]
    return np.cos(freqs), np.sin(freqs)

def apply_rope_np(x, cos, sin):
    B, T, H, D = x.shape
    x1, x2 = x[..., :D//2], x[..., D//2:]
    c = cos[None, :, None, :]; s = sin[None, :, None, :]
    return np.concatenate([x1*c - x2*s, x1*s + x2*c], axis=-1)

class BitLinearNP:
    def __init__(self, w):
        self.weight = w
        g = max(float(np.abs(w).mean()), 1e-5)
        self.g = g
        self.wq = np.round(w / g).astype(np.int8).clip(-1, 1) * g
    def forward(self, x):
        x = rms_norm_np(x, eps=1e-6)
        ma = np.clip(np.abs(x).max(axis=-1, keepdims=True), 1e-5, None)
        s = 127.0 / ma
        xq = np.round(x * s).astype(np.int8).clip(-128, 127) / s
        return np.dot(xq, self.wq.T).astype(np.float32)

def attn_np(x, cos, sin, q_w, k_w, v_w, o_w, n_head, n_kv_head, head_dim):
    B, T, D = x.shape
    q = BitLinearNP(q_w).forward(x).reshape(B, T, n_head, head_dim)
    k = BitLinearNP(k_w).forward(x).reshape(B, T, n_kv_head, head_dim)
    v = BitLinearNP(v_w).forward(x).reshape(B, T, n_kv_head, head_dim)
    q = apply_rope_np(q, cos[:T], sin[:T])
    k = apply_rope_np(k, cos[:T], sin[:T])
    if n_kv_head != n_head:
        r = n_head // n_kv_head
        k = np.repeat(k, r, axis=2); v = np.repeat(v, r, axis=2)
    q = q.transpose(0,2,1,3); k = k.transpose(0,2,1,3); v = v.transpose(0,2,1,3)
    QK = np.matmul(q, k.transpose(0,1,3,2)) / math.sqrt(head_dim)
    mask = np.triu(np.ones((T,T), bool), k=1)[None,None]
    QK = QK - np.where(mask, np.inf, 0.0)
    QK = QK - np.max(QK, axis=-1, keepdims=True)
    a = np.exp(QK); a = a / np.sum(a, axis=-1, keepdims=True)
    y = np.matmul(a, v).transpose(0,2,1,3).reshape(B, T, -1)
    return BitLinearNP(o_w).forward(y).astype(np.float32)

def mlp_np(x, g_w, u_w, d_w):
    gate = BitLinearNP(g_w).forward(x)
    up = BitLinearNP(u_w).forward(x)
    gate = gate * (1.0/(1.0+np.exp(-gate)))
    return BitLinearNP(d_w).forward(gate*up).astype(np.float32)

def stat(name, a, b):
    d = np.abs(a.astype(np.float32) - b.astype(np.float32))
    print(f"{name:26s} max|d|={d.max():.4e}  mean|d|={d.mean():.4e}  "
          f"ref_absmax={np.abs(b).max():.3e}  scale={d.max()/max(np.abs(b).max(),1e-9):.3e}")
    return d.max()

def main():
    T = int(sys.argv[1]) if len(sys.argv) > 1 else 64
    # ---- v4 torch model ----
    cfg = V4.Config(seq_len=T, micro=1, device="cpu")
    model, ckpt = V4.load_model(cfg, CKPT)
    model.to("cpu"); model.eval()
    sd = {k: v.numpy() for k, v in ckpt["model"].items()}

    # ---- shared tokens ----
    tokens = np.fromfile(VAL, dtype=np.uint8).astype(np.int64)
    tokens = tokens[:T]
    idx = tokens[None, :]

    # ---- golden numpy forward, layer by layer ----
    head_dim = cfg.n_embd // cfg.n_head
    cos, sin = rope_cache_np(cfg.block_size*2, head_dim, cfg.rope_theta)
    x_np = sd["wte.weight"][idx].astype(np.float32)   # (1,T,D)
    x_t = model.wte(torch.from_numpy(idx))            # (1,T,D)
    stat("emb", x_t.detach().numpy(), x_np)

    for i in range(cfg.n_layer):
        p = f"blocks.{i}."
        # golden
        normed = rms_norm_np(x_np) * sd[p+"n1.weight"]
        a_np = attn_np(normed, cos, sin, sd[p+"attn.q.weight"], sd[p+"attn.k.weight"],
                       sd[p+"attn.v.weight"], sd[p+"attn.o.weight"], cfg.n_head, cfg.n_kv_head, head_dim)
        x_np = x_np + a_np
        normed2 = rms_norm_np(x_np) * sd[p+"n2.weight"]
        m_np = mlp_np(normed2, sd[p+"mlp.gate.weight"], sd[p+"mlp.up.weight"], sd[p+"mlp.down.weight"])
        x_np = x_np + m_np

        # torch full block
        x_t = model.blocks[i](x_t, None, None)
        stat(f"block{i}_attnout", None if False else x_t.detach().numpy(), x_np)

    normed_t = rms_norm_np(x_t.detach().numpy()) * sd["norm.weight"]
    normed_n = rms_norm_np(x_np) * sd["norm.weight"]
    stat("final_norm", normed_t, normed_n)
    logits_t = normed_t @ sd["wte.weight"].T
    logits_n = normed_n @ sd["wte.weight"].T
    stat("logits", logits_t, logits_n)
    print("logits torch absmax:", np.abs(logits_t).max(), " numpy absmax:", np.abs(logits_n).max())

if __name__ == "__main__":
    main()
