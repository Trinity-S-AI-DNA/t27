import sys, torch, torch.nn.functional as F, math, numpy as np
torch.set_num_threads(1)
sys.path.insert(0,'/Users/playom/t27/igla_eval')
from igla_inference import Config, load_model
CKPT='/Users/playom/igla-train25m-resume/ckpt.pt'; VAL='/Users/playom/igla-train25m-resume/data/val/tasks.bin'
cfg=Config(device='cpu',micro=1,seq_len=64); model,ckpt=load_model(cfg,CKPT); sd=ckpt['model']
raw=open(VAL,'rb').read(); n=24*64
arr=np.frombuffer(raw[:n],dtype=np.uint8).astype('int64')
x=torch.from_numpy(arr).view(1,n); X,Y=x[:,:-1],x[:,1:]
D=384; NH=6; HD=64; NKV=2; THETA=10000.0; sc=1/math.sqrt(HD)
def rmsn(v,w,eps=1e-6): return v/v.pow(2).mean(-1,keepdim=True).add(eps).sqrt()*w
def rope(x, theta=10000.0, interleaved=False):
    B,T,H,hd=x.shape
    # positions
    pos=torch.arange(T,device=x.device,dtype=x.dtype).unsqueeze(1)  # T,1
    inv=1.0/(theta**(torch.arange(0,hd,2,device=x.device,dtype=x.dtype)/hd))  # hd/2
    ang=pos*inv  # T,hd/2
    if interleaved:
        # pairs (x0,x1),(x2,x3)... at freqs ang[:,0],ang[:,0],ang[:,1],ang[:,1]...
        x1=x[...,0::2]; x2=x[...,1::2]
        cos=ang.cos().unsqueeze(0).unsqueeze(2); sin=ang.sin().unsqueeze(0).unsqueeze(2)
        out=torch.stack([x1*cos-x2*sin, x1*sin+x2*cos],dim=-1).reshape(B,T,H,hd)
    else:
        # paired: first half vs second half
        x1=x[...,:hd//2]; x2=x[...,hd//2:]
        cos=ang.cos().unsqueeze(0).unsqueeze(2); sin=ang.sin().unsqueeze(0).unsqueeze(2)
        out=torch.cat([x1*cos-x2*sin, x1*sin+x2*cos],dim=-1)
    return out
def run(swap_gu=False, rope_mode='paired', norm='final'):
    B,T=X.shape
    xs=sd['wte.weight'][X]
    for i in range(8):
        p=f'blocks.{i}.'
        h=rmsn(xs,sd[p+'n1.weight'])
        q=F.linear(h,sd[p+'attn.q.weight']).view(B,T,NH,HD)
        k=F.linear(h,sd[p+'attn.k.weight']).view(B,T,NKV,HD)
        v=F.linear(h,sd[p+'attn.v.weight']).view(B,T,NKV,HD)
        q=rope(q,THETA,interleaved=(rope_mode=='interleaved'))
        k=rope(k,THETA,interleaved=(rope_mode=='interleaved'))
        qh=q.transpose(1,2)  # B,NH,T,HD
        kh=k.transpose(1,2); vh=v.transpose(1,2)
        y=F.scaled_dot_product_attention(qh,kh,vh,is_causal=True,enable_gqa=True,scale=sc).transpose(1,2).reshape(B,T,D)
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
import numpy as np
print('%-24s %8s %6s'%('variant','loss','top1%'))
for swap in (False,True):
  for rm in ('paired','interleaved'):
    print('%-24s %8s %6s'%((('swap' if swap else 'noswap')+'_'+rm),*run(swap,rm)))
