#!/usr/bin/env python3
"""Narrow down attention: q/k/v projections, rope, then SDPA vs golden softmax."""
import sys, math
import numpy as np
import torch
import torch.nn.functional as F

sys.path.insert(0, "/Users/playom/t27/igla_eval")
import igla_inference_v4 as V4

CKPT = "/Users/playom/igla-train25m-resume/ckpt.pt"
VAL = "/Users/playom/igla-train25m-resume/data/val/tasks.bin"

def rms_norm_np(x, eps=1e-6):
    r2 = (x * x).mean(axis=-1, keepdims=True) + eps
    return x / np.sqrt(r2)

def stat(name, a, b):
    a = np.asarray(a, np.float32); b = np.asarray(b, np.float32)
    d = np.abs(a - b)
    print(f"{name:26s} max|d|={d.max():.4e}  mean|d|={d.mean():.4e}  "
          f"ref_absmax={np.abs(b).max():.4e}  rel={d.max()/max(np.abs(b).max(),1e-12):.4e}")

def bitlinear_np(x, w):
    x = rms_norm_np(x)
    ma = np.clip(np.abs(x).max(axis=-1, keepdims=True), 1e-5, None)
    s = 127.0/ma
    xq = np.round(x*s).astype(np.int8).clip(-128,127)/s
    g = max(float(np.abs(w).mean()),1e-5)
    wq = np.round(w/g).astype(np.int8).clip(-1,1)*g
    return np.dot(xq, wq.T).astype(np.float32)

def rope_np(x, c, s):
    B,Tt,H,Dd = x.shape
    x1,x2 = x[..., :Dd//2], x[..., Dd//2:]
    c = c[None,:,None,:]; ss = s[None,:,None,:]
    return np.concatenate([x1*c - x2*ss, x1*ss + x2*c], axis=-1)

def rope_t(x, head_dim):
    B,Tt,H,Dd = x.shape
    inv = 10000.0 ** (-2*torch.arange(0, head_dim//2, dtype=torch.float32)/head_dim)
    tt = torch.arange(Tt, dtype=torch.float32)
    freqs = tt[:,None]*inv
    c = torch.cos(freqs); s = torch.sin(freqs)
    c = c[None,:,None,:]; ss = s[None,:,None,:]
    x1 = x[..., :Dd//2]; x2 = x[..., Dd//2:]
    return torch.cat([x1*c - x2*ss, x1*ss + x2*c], dim=-1)

def main():
    T = int(sys.argv[1]) if len(sys.argv) > 1 else 64
    cfg = V4.Config(seq_len=T, micro=1, device="cpu")
    model, ckpt = V4.load_model(cfg, CKPT)
    model.eval()
    sd = {k: v.numpy() for k, v in ckpt["model"].items()}

    tokens = np.fromfile(VAL, dtype=np.uint8).astype(np.int64)[:T]
    idx = tokens[None, :]
    x_t = model.wte(torch.from_numpy(idx))
    x_np = sd["wte.weight"][idx].astype(np.float32)

    head_dim = cfg.n_embd // cfg.n_head
    p = "blocks.0."
    blk = model.blocks[0]

    with torch.no_grad():
        normed_t = V4.rms_norm(x_t) * torch.from_numpy(sd[p+"n1.weight"])
        normed_n = rms_norm_np(x_np) * sd[p+"n1.weight"]
        stat("normed1", normed_t.detach().numpy(), normed_n)

        inv = 10000.0 ** -(np.arange(0, head_dim, 2, dtype=np.float64)/head_dim)
        tt = np.arange(T, dtype=np.float64)
        freqs = tt[:,None]*inv[None,:]
        c_np = np.cos(freqs); s_np = np.sin(freqs)

        # q/k/v projections: torch vs numpy
        q_t = blk.attn.q(normed_t)
        k_t = blk.attn.k(normed_t)
        v_t = blk.attn.v(normed_t)
        q_n = bitlinear_np(normed_n, sd[p+"attn.q.weight"]).reshape(1,T,cfg.n_head,head_dim)
        k_n = bitlinear_np(normed_n, sd[p+"attn.k.weight"]).reshape(1,T,cfg.n_kv_head,head_dim)
        v_n = bitlinear_np(normed_n, sd[p+"attn.v.weight"]).reshape(1,T,cfg.n_kv_head,head_dim)
        q_t = q_t.view(1,T,cfg.n_head,head_dim); k_t = k_t.view(1,T,cfg.n_kv_head,head_dim); v_t = v_t.view(1,T,cfg.n_kv_head,head_dim)
        stat("attn.q", q_t.detach().numpy(), q_n)
        stat("attn.k", k_t.detach().numpy(), k_n)
        stat("attn.v", v_t.detach().numpy(), v_n)

        # rope
        q_t = rope_t(q_t, head_dim); k_t = rope_t(k_t, head_dim)
        q_n = rope_np(q_n, c_np, s_np); k_n = rope_np(k_n, c_np, s_np)
        stat("attn.q.rope", q_t.detach().numpy(), q_n)
        stat("attn.k.rope", k_t.detach().numpy(), k_n)

        # gqa repeat
        k_t = k_t.repeat_interleave(cfg.n_head//cfg.n_kv_head, dim=2)
        v_t = v_t.repeat_interleave(cfg.n_head//cfg.n_kv_head, dim=2)
        k_n = np.repeat(k_n, cfg.n_head//cfg.n_kv_head, axis=2); v_n = np.repeat(v_n, cfg.n_head//cfg.n_kv_head, axis=2)
        stat("attn.k.rep", k_t.detach().numpy(), k_n)
        stat("attn.v.rep", v_t.detach().numpy(), v_n)

        # transpose + SDPA vs golden softmax
        q_t = q_t.transpose(1,2); k_t = k_t.transpose(1,2); v_t = v_t.transpose(1,2)
        q_n = q_n.transpose(0,2,1,3); k_n = k_n.transpose(0,2,1,3); v_n = v_n.transpose(0,2,1,3)
        y_t = F.scaled_dot_product_attention(q_t, k_t, v_t, is_causal=True)
        QK = np.matmul(q_n, k_n.transpose(0,1,3,2))/math.sqrt(head_dim)
        mask = np.triu(np.ones((T,T),bool),k=1)[None,None]
        QK = QK - np.where(mask, np.inf, 0.0)
        QK = QK - np.max(QK, axis=-1, keepdims=True)
        a = np.exp(QK); a = a/np.sum(a, axis=-1, keepdims=True)
        y_n = np.matmul(a, v_n).transpose(0,2,1,3).reshape(1,T,-1)
        y_t = y_t.transpose(1,2).reshape(1,T,-1)
        stat("attn.y (SDPA vs golden softmax)", y_t.detach().numpy(), y_n)

        # o projection
        o_t = blk.attn.o(y_t).detach().numpy()
        o_n = bitlinear_np(y_n, sd[p+"attn.o.weight"])
        stat("attn.o.out", o_t, o_n)

if __name__ == "__main__":
    main()
