import sys, torch, torch.nn.functional as F, math, numpy as np
torch.set_num_threads(1)
sys.path.insert(0,'/Users/playom/t27/igla_eval')
from igla_inference import Config, load_model
CKPT='/Users/playom/igla-train25m-resume/ckpt.pt'; VAL='/Users/playom/igla-train25m-resume/data/val/tasks.bin'
cfg=Config(device='cpu',micro=1,seq_len=2048); model,ckpt=load_model(cfg,CKPT); sd=ckpt['model']
raw=open(VAL,'rb').read()
print("val bytes:", len(raw))
NH,NKV,HD,THETA=6,2,64,10000.0; D=384; sc=1/math.sqrt(HD)
def rmsn(v,w,eps=1e-6): return v/v.pow(2).mean(-1,keepdim=True).add(eps).sqrt()*w
def rope(x,inter=True):
    B,T,H,hd=x.shape
    pos=torch.arange(T,device=x.device,dtype=x.dtype).unsqueeze(1)
    inv=1.0/(THETA**(torch.arange(0,hd,2,device=x.device,dtype=x.dtype)/hd))
    ang=pos*inv; cos=ang.cos().unsqueeze(0).unsqueeze(2); sin=ang.sin().unsqueeze(0).unsqueeze(2)
    if inter:
        x1=x[...,0::2]; x2=x[...,1::2]
        return torch.stack([x1*cos-x2*sin,x1*sin+x2*cos],dim=-1).reshape(B,T,H,hd)
    x1=x[...,:hd//2]; x2=x[...,hd//2:]
    return torch.cat([x1*cos-x2*sin,x1*sin+x2*cos],dim=-1)
def fwd(X,inter,swap):
    B,T=X.shape; xs=sd['wte.weight'][X]
    for i in range(8):
        p=f'blocks.{i}.'; h=rmsn(xs,sd[p+'n1.weight'])
        q=rope(F.linear(h,sd[p+'attn.q.weight']).view(B,T,NH,HD),inter)
        k=rope(F.linear(h,sd[p+'attn.k.weight']).view(B,T,NKV,HD),inter)
        v=F.linear(h,sd[p+'attn.v.weight']).view(B,T,NKV,HD)
        y=F.scaled_dot_product_attention(q.transpose(1,2),k.transpose(1,2),v.transpose(1,2),
            is_causal=True,enable_gqa=True,scale=sc).transpose(1,2).reshape(B,T,D)
        xs=xs+F.linear(y,sd[p+'attn.o.weight'])
        h2=rmsn(xs,sd[p+'n2.weight'])
        g2=F.linear(h2,sd[p+'mlp.gate.weight']); u=F.linear(h2,sd[p+'mlp.up.weight'])
        if swap: g2,u=u,g2
        xs=xs+F.linear(F.silu(g2)*u,sd[p+'mlp.down.weight'])
    return rmsn(xs,sd['norm.weight'])@sd['wte.weight'].T
def score(nb,inter,swap):
    arr=np.frombuffer(raw[:nb],dtype=np.uint8).astype('int64')
    x=torch.from_numpy(arr).view(1,nb)
    lg=fwd(x[:,:-1],inter,swap); Y=x[:,1:]
    lp=F.cross_entropy(lg.reshape(-1,256),Y.reshape(-1)).item()
    top1=(lg.argmax(-1)==Y).float().mean().item()*100
    return round(lp,4),round(top1,2)
print("nb   inter swap  loss    top1%  (target loss 2.4668, random=5.55)")
for nb in (2048,4096):
    for inter in (True,False):
        for swap in (False,True):
            l,t=score(nb,inter,swap)
            print("%5d %-5s %-5s %7.4f %6.2f"%(nb,inter,swap,l,t))
