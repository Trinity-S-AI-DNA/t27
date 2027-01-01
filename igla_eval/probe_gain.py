import sys, math, torch, torch.nn.functional as F
torch.set_num_threads(1)
sys.path.insert(0, '/Users/playom/t27/igla_eval')
from igla_inference import Config, load_model
CKPT='/Users/playom/igla-train25m-resume/ckpt.pt'
VAL='/Users/playom/igla-train25m-resume/data/val/tasks.bin'
cfg=Config(device='cpu',micro=1,seq_len=64); model,ckpt=load_model(cfg,CKPT); sd=ckpt['model']
raw=open(VAL,'rb').read(); n=24*64
arr=np.frombuffer(raw[:n],dtype=np.uint8).astype('int64') if (np:=__import__('numpy')) else None
x=torch.from_numpy(arr).view(1,n); X,Y=x[:,:-1],x[:,1:]
def eff(W,dz,mode,g):
    if mode=='fp32': return g*W
    if mode=='row_mean': a=W.abs().mean(dim=1,keepdim=True)
    elif mode=='scalar_mean': a=W.abs().mean()
    elif mode=='row_std': a=W.pow(2).mean(dim=1,keepdim=True).sqrt()
    elif mode=='scalar_std': a=W.pow(2).mean().sqrt()
    elif mode=='row_max': a=W.abs().amax(dim=1,keepdim=True)
    t=torch.where(W.abs()>=dz*a,W.sign(),torch.zeros_like(W))
    return g*a*t
def run(dz,mode,g):
    def lw(nm): return eff(sd[nm],dz,mode,g)
    B,T=X.shape; xs=sd['wte.weight'][X]
    for i in range(8):
        p=f'blocks.{i}.'
        def rmsn(v,w): return v/v.pow(2).mean(-1,keepdim=True).add(1e-6).sqrt()*w
        h=rmsn(xs,sd[p+'n1.weight'])
        q=F.linear(h,lw(p+'attn.q.weight')); k=F.linear(h,lw(p+'attn.k.weight')); v=F.linear(h,lw(p+'attn.v.weight'))
        qh=q.view(B,T,3,128).transpose(1,2); kh=k.view(B,T,1,128).transpose(1,2); vh=v.view(B,T,1,128).transpose(1,2)
        y=F.scaled_dot_product_attention(qh,kh,vh,is_causal=True,enable_gqa=True).transpose(1,2).reshape(B,T,384)
        xs=xs+F.linear(y,lw(p+'attn.o.weight'))
        h2=rmsn(xs,sd[p+'n2.weight'])
        g2=F.linear(h2,lw(p+'mlp.gate.weight')); u=F.linear(h2,lw(p+'mlp.up.weight'))
        xs=xs+F.linear(F.silu(g2)*u,lw(p+'mlp.down.weight'))
    xs=rmsn(xs,sd['norm.weight']); logits=xs@sd['wte.weight'].T
    return F.cross_entropy(logits.reshape(-1,256),Y.reshape(-1)).item()
print('gain sweep: W_eff = g * alpha * sign(W)  (sample 24x64)')
for mode in ['row_mean','scalar_mean','row_std','row_max']:
    row=[]
    for g in [0.5,1,2,3,5,8,12,20,30]:
        row.append((g,round(run(0.0,mode,g),3)))
    print(mode, row)
