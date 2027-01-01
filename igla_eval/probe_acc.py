import sys, torch, torch.nn.functional as F, numpy as np
torch.set_num_threads(1)
sys.path.insert(0,'/Users/playom/t27/igla_eval')
from igla_inference import Config, load_model
CKPT='/Users/playom/igla-train25m-resume/ckpt.pt'; VAL='/Users/playom/igla-train25m-resume/data/val/tasks.bin'
cfg=Config(device='cpu',micro=1,seq_len=64); model,ckpt=load_model(cfg,CKPT); sd=ckpt['model']
raw=open(VAL,'rb').read(); n=24*64
arr=np.frombuffer(raw[:n],dtype=np.uint8).astype('int64'); x=torch.from_numpy(arr).view(1,n); X,Y=x[:,:-1],x[:,1:]
def eff(W,mode,dz=0.0):
    if mode=='fp32': return W
    a=W.abs().mean(dim=1,keepdim=True) if mode=='row_mean' else W.abs().mean()
    return a*torch.where(W.abs()>=dz*a,W.sign(),torch.zeros_like(W))
def logits(mode='fp32',dz=0.0,headsign=1.0,noscale=False):
    def lw(nm): return eff(sd[nm],mode,dz)
    B,T=X.shape; xs=sd['wte.weight'][X]
    sc=1.0 if noscale else 1/np.sqrt(128)
    for i in range(8):
        p=f'blocks.{i}.'
        def rmsn(v,w): return v/v.pow(2).mean(-1,keepdim=True).add(1e-6).sqrt()*w
        h=rmsn(xs,sd[p+'n1.weight'])
        q=F.linear(h,lw(p+'attn.q.weight')); k=F.linear(h,lw(p+'attn.k.weight')); v=F.linear(h,lw(p+'attn.v.weight'))
        qh=q.view(B,T,3,128).transpose(1,2); kh=k.view(B,T,1,128).transpose(1,2); vh=v.view(B,T,1,128).transpose(1,2)
        y=F.scaled_dot_product_attention(qh,kh,vh,is_causal=True,enable_gqa=True,scale=sc).transpose(1,2).reshape(B,T,384)
        xs=xs+F.linear(y,lw(p+'attn.o.weight'))
        h2=rmsn(xs,sd[p+'n2.weight'])
        g2=F.linear(h2,lw(p+'mlp.gate.weight')); u=F.linear(h2,lw(p+'mlp.up.weight'))
        xs=xs+F.linear(F.silu(g2)*u,lw(p+'mlp.down.weight'))
    xs=rmsn(xs,sd['norm.weight']); return xs@(headsign*sd['wte.weight']).T
def acc(L):
    lp=F.cross_entropy(L.reshape(-1,256),Y.reshape(-1)).item()
    top1=(L.argmax(-1)==Y).float().mean().item()
    r=(L> L.gather(-1,Y.unsqueeze(-1))).sum(-1).float().mean().item()
    return round(lp,3),round(top1*100,2),round(r,1)
print('mode          loss  top1%  mean_rank(0=best,127=rand)')
for m in ['fp32','row_mean','scalar_mean']:
    for hs in [1.0,-1.0]:
        print('%-11s hs=%+d %s'%(m,hs,acc(logits(m,headsign=hs))))
print('%-11s       %s'%('noscale',acc(logits('row_mean',noscale=True))))
