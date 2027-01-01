#!/usr/bin/env python3
"""Drill into block 0: compare each sub-op torch vs numpy."""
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
    print(f"{name:28s} max|d|={d.max():.4e}  mean|d|={d.mean():.4e}  "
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

def main():
    T = int(sys.argv[1]) if len(sys.argv) > 1 else 64
    cfg = V4.Config(seq_len=T, micro=1, device="cpu")
    model, ckpt = V4.load_model(cfg, CKPT)
    model.eval()
    sd = {k: v.numpy() for k, v in ckpt["model"].items()}

    tokens = np.fromfile(VAL, dtype=np.uint8).astype(np.int64)[:T]
    idx = tokens[None, :]
    x_t = model.wte(torch.from_numpy(idx))          # torch
    x_np = sd["wte.weight"][idx].astype(np.float32)

    head_dim = cfg.n_embd // cfg.n_head
    p = "blocks.0."
    blk = model.blocks[0]

    inv = 10000.0 ** -(np.arange(0, head_dim, 2, dtype=np.float64)/head_dim)
    tt = np.arange(T, dtype=np.float64)
    freqs = tt[:,None]*inv[None,:]
    c_np = np.cos(freqs); s_np = np.sin(freqs)

    stat("emb", x_t.detach().numpy(), x_np)

    with torch.no_grad():
        normed_t = V4.rms_norm(x_t) * torch.from_numpy(sd[p+"n1.weight"])
        normed_n = rms_norm_np(x_np) * sd[p+"n1.weight"]
        stat("normed1", normed_t.detach().numpy(), normed_n)

        attn_t = blk.attn(normed_t, None, None).detach().numpy()
        # golden attn internals
        q_n = bitlinear_np(normed_n, sd[p+"attn.q.weight"]).reshape(1,T,cfg.n_head,head_dim)
        k_n = bitlinear_np(normed_n, sd[p+"attn.k.weight"]).reshape(1,T,cfg.n_kv_head,head_dim)
        v_n = bitlinear_np(normed_n, sd[p+"attn.v.weight"]).reshape(1,T,cfg.n_kv_head,head_dim)
        q_n = rope_np(q_n, c_np, s_np); k_n = rope_np(k_n, c_np, s_np)
        k_n = np.repeat(k_n, cfg.n_head//cfg.n_kv_head, axis=2); v_n = np.repeat(v_n, cfg.n_head//cfg.n_kv_head, axis=2)
        q_n = q_n.transpose(0,2,1,3); k_n = k_n.transpose(0,2,1,3); v_n = v_n.transpose(0,2,1,3)
        QK = np.matmul(q_n, k_n.transpose(0,1,3,2))/math.sqrt(head_dim)
        mask = np.triu(np.ones((T,T),bool),k=1)[None,None]
        QK = QK - np.where(mask, np.inf, 0.0)
        QK = QK - np.max(QK, axis=-1, keepdims=True)
        a = np.exp(QK); a = a/np.sum(a, axis=-1, keepdims=True)
        y_n = np.matmul(a, v_n).transpose(0,2,1,3).reshape(1,T,-1)
        o_n = bitlinear_np(y_n, sd[p+"attn.o.weight"])
        stat("attn.o.out", attn_t, o_n)

        x1_t = x_t.detach().numpy() + attn_t
        x1_n = x_np + o_n
        stat("x+attn", x1_t, x1_n)

        normed2_t = V4.rms_norm(torch.from_numpy(x1_t)) * torch.from_numpy(sd[p+"n2.weight"])
        normed2_n = rms_norm_np(x1_n) * sd[p+"n2.weight"]
        stat("normed2", normed2_t.detach().numpy(), normed2_n)

        mlp_t = blk.mlp(normed2_t).detach().numpy()
        gate_n = bitlinear_np(normed2_n, sd[p+"mlp.gate.weight"])
        up_n = bitlinear_np(normed2_n, sd[p+"mlp.up.weight"])
        gate_n = gate_n*(1.0/(1.0+np.exp(-gate_n)))
        mlp_n = bitlinear_np(gate_n*up_n, sd[p+"mlp.down.weight"])
        stat("mlp.out", mlp_t, mlp_n)

        x2_t = x1_t + mlp_t; x2_n = x1_n + mlp_n
        stat("block0.out", x2_t, x2_n)

if __name__ == "__main__":
    main()
