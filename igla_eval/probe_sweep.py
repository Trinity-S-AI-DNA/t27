import sys, torch, torch.nn.functional as F, math, numpy as np
torch.set_num_threads(1)
sys.path.insert(0,'/Users/playom/t27/igla_eval')
from igla_inference import Config, load_model
CKPT='/Users/playom/igla-train25m-resume/ckpt.pt'; VAL='/Users/playom/igla-train25m-resume/data/val/tasks.bin'
cfg=Config(device='cpu',micro=1,seq_len=256); model,ckpt=load_model(cfg,CKPT); sd=ckpt['model']
raw=open(VAL,'rb').read(); N=32*256
arr=np.frombuffer(raw[:N],dtype=np.uint8).astype('int64')
x=torch.from_numpy(arr).view(1,N); X,Y=x[:,:-1],x[:,1:]
NH,NKV,HD,THETA=6,2,64,10000.0; D=384; sc=1/math.sqrt(HD)
def rmsn(v,w,eps=1e-6): return v/v.pow(2).mean(-1,keepdim=True).add(eps).sqrt()*w
def rope(x):
    B,T,H,hd=x.shape
    pos=torch.arange(T,device=x.device,dtype=x.dtype).unsqueeze(1)
    inv=1.0/(THETA**(torch.arange(0,hd,2,device=x.device,dtype=x.dtype)/hd))
    ang=pos*inv; cos=ang.cos().unsqueeze(0).unsqueeze(2); sin=ang.sin().unsqueeze(0).unsqueeze(2)
    x1=x[...,:hd//2]; x2=x[...,hd//2:]
    return torch.cat([x1*cos-x2*sin,x1*sin+x2*cos],dim=-1)
# quantize modes
def quant(w, mode, dz):
    s=w.sign()
    if mode=='none': return w
    if dz>0: t=torch.where(w.abs()>=dz*w.abs().mean(),s,torch.zeros_like(w))
    else: t=s
    if mode=='rowmean': a=w.abs().mean(1,keepdim=True)
    elif mode=='rowmax': a=w.abs().amax(1,keepdim=True)
    elif mode=='colmean': a=w.abs().mean(0,keepdim=True)
    elif mode=='mean': a=w.abs().mean()
    elif mode=='max': a=w.abs().amax()
    elif mode=='signonly': a=torch.ones_like(w)
    return a*t
def fwd(mode,dz,swap=False):
    B,T=X.shape; xs=sd['wte.weight'][X]
    for i in range(8):
        p=f'blocks.{i}.'; h=rmsn(xs,sd[p+'n1.weight'])
        q=rope(F.linear(h,quant(sd[p+'attn.q.weight'],mode,dz)).view(B,T,NH,HD))
        k=rope(F.linear(h,quant(sd[p+'attn.k.weight'],mode,dz)).view(B,T,NKV,HD))
        v=F.linear(h,quant(sd[p+'attn.v.weight'],mode,dz)).view(B,T,NKV,HD)
        y=F.scaled_dot_product_attention(q.transpose(1,2),k.transpose(1,2),v.transpose(1,2),
            is_causal=True,enable_gqa=True,scale=sc).transpose(1,2).reshape(B,T,D)
        xs=xs+F.linear(y,quant(sd[p+'attn.o.weight'],mode,dz))
        h2=rmsn(xs,sd[p+'n2.weight'])
        g2=F.linear(h2,quant(sd[p+'mlp.gate.weight'],mode,dz)); u=F.linear(h2,quant(sd[p+'mlp.up.weight'],mode,dz))
        if swap: g2,u=u,g2
        xs=xs+F.linear(F.silu(g2)*u,quant(sd[p+'mlp.down.weight'],mode,dz))
    return rmsn(xs,sd['norm.weight'])@sd['wte.weight'].T
def score(mode,dz,swap=False):
    lg=fwd(mode,dz,swap); lp=F.cross_entropy(lg.reshape(-1,256),Y.reshape(-1)).item()
    top1=(lg.argmax(-1)==Y).float().mean().item()*100
    return round(lp,3),round(top1,2)
print("%-10s %4s  %8s %6s  |  swap"%('mode','dz','loss','top1'))
for mode in ('rowmean','rowmax','colmean','mean','max','signonly','none'):
    for dz in (0.0,0.5,1.0):
        l,t=score(mode,dz)
        print("%-10s %4.1f  %8.3f %6.2f"%(mode,dz,l,t))
