import torch
ck=torch.load('/Users/playom/igla-train25m-resume/ckpt.pt',map_location='cpu')
print("TOP KEYS:", list(ck.keys()))
print("RUN:", ck.get('run'))
sd=ck['model']
for k in sd:
    if 'attn' in k or k in ('wte.weight','norm.weight'):
        print(k, tuple(sd[k].shape))
