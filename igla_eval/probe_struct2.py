import sys, torch, torch.nn.functional as F, numpy as np, itertools
torch.set_num_threads(1)
sys.path.insert(0,'/Users/playom/t27/igla_eval')
from igla_inference import Config, load_model
CKPT='/Users/playom/igla-train25m-resume/ckpt.pt'; VAL='/Users/playom/igla-train25m-resume/data/val/tasks.bin'
cfg=Config(device='cpu',micro=1,seq_len=64); model,ckpt=load_model(cfg,CKPT); sd=ckpt['model']
raw=open(VAL,'rb').read(); n=24*64
arr=np.frombuffer(raw[:n],dtype=np.uint8).astype('int64'); x=torch.from_numpy(arr).view(1,n); X,Y=x[:,:-1],x[:,1:]
D=384; sc=1/np.sqrt(128)
def rmsn(v,w,eps=1e-6): return v/v.pow(2).mean(-1,keepdim=True).add(eps).sqrt()*w
def run(emb_scale=1.0, swap_gu=False, norm='final', attn_scale=True, mlp='swiglu', attn_tern=False):
    B,T=X.shape
    xs=sd['wte.weight'][X]*emb_scale
    for i in range(8):
        p=f'blocks.{i}.'
        h=rmsn(xs,sd[p+'n1.weight'])
        q=F.linear(h,sd[p+'attn.q.weight']); k=F.linear(h,sd[p+'attn.k.weight']); v=F.linear(h,sd[p+'attn.v.weight'])
        qh=q.view(B,T,3,128).transpose(1,2); kh=k.view(B,T,1,128).transpose(1,2); vh=v.view(B,T,1,128).transpose(1,2)
        s=sc if attn_scale else 1.0
        y=F.scaled_dot_product_attention(qh,kh,vh,is_causal=True,enable_gqa=True,scale=s).transpose(1,2).reshape(B,T,384)
        xs=xs+F.linear(y,sd[p+'attn.o.weight'])
        h2=rmsn(xs,sd[p+'n2.weight'])
        g2=F.linear(h2,sd[p+'mlp.gate.weight']); u=F.linear(h2,sd[p+'mlp.up.weight'])
        if swap_gu: g2,u=u,g2
        hh=F.silu(g2)*u
        xs=xs+F.linear(hh,sd[p+'mlp.down.weight'])
    if norm=='final': xs=rmsn(xs,sd['norm.weight'])
    logits=xs@sd['wte.weight'].T
    lp=F.cross_entropy(logits.reshape(-1,256),Y.reshape(-1)).item()
    top1=(logits.argmax(-1)==Y).float().mean().item()*100
    return round(lp,3),round(top1,2)
print('%-28s %8s %6s'%('variant','loss','top1%'))
print('%-28s %8s %6s'%('baseline',*run()))
print('%-28s %8s %6s'%('swap_gate_up',*run(swap_gu=True)))
print('%-28s %8s %6s'%('emb_scale_sqrt384',*run(emb_scale=np.sqrt(384))))
print('%-28s %8s %6s'%('no_final_norm',*run(norm='none')))
print('%-28s %8s %6s'%('attn_scale_1',*run(attn_scale=False)))
print('%-28s %8s %6s'%('no_norm+swaps',*run(norm='none',swap_gu=True)))
print('%-28s %8s %6s'%('emb_sqrt+no_norm',*run(emb_scale=np.sqrt(384),norm='none')))
