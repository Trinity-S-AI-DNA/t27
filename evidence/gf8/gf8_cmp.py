#!/usr/bin/env python3
import sys, math, importlib.util
sys.path.insert(0, "/tmp")
import gf8_t27 as T27  # from .t27
spec = importlib.util.spec_from_file_location("ref", "/tmp/gf8_reference/gf8.py")
ref = importlib.util.module_from_spec(spec); spec.loader.exec_module(ref)

def eqf(a, b):
    if math.isnan(a) and math.isnan(b): return True
    if math.isinf(a) and math.isinf(b): return a == b
    return a == b

# 1. All 256 decode codes
print("=== decode: 256 raw codes ===")
dec_diff = []
for raw in range(256):
    a, b = T27.decode(raw), ref.decode(raw)
    if not eqf(a, b):
        dec_diff.append((raw, a, b))
print("decode diffs:", len(dec_diff))
for d in dec_diff[:10]: print("  ", d)

# 2. All 256 encode round-trip: encode(decode(raw))
print("\n=== encode(decode(raw)): 256 codes ===")
rt_diff = []
for raw in range(256):
    a, b = T27.encode(T27.decode(raw)), ref.encode(ref.decode(raw))
    if a != b:
        rt_diff.append((raw, a, b))
print("encode(decode) diffs:", len(rt_diff))
for d in rt_diff[:10]: print("  ", d)

# 3. Dense encode sweep over all raw-code values + boundaries
print("\n=== dense encode sweep (boundaries) ===")
bound = [0.25, -0.25, 15.5, -15.5, 15.75, -15.75, 15.5001, 15.625, 15.63,
         0.24999, 0.24, 0.244140625, 0.2490, 0.2501, 0.26,
         0.0, -0.0, 1e-30, -1e-30, 0.00390625, 16.0, -16.0]
enc_diff = []
for v in bound:
    a, b = T27.encode(v), ref.encode(v)
    mark = "  " if a == b else "XX"
    if a != b: enc_diff.append((v, a, b))
    print(f"  {mark} v={v!r:>14}  .t27=0x{a:02X}  ref=0x{b:02X}")

# 4. Full dense grid sweep: -20.0..20.0 step 0.001
print("\n=== dense grid -20..20 step 0.001 (encode) ===")
grid_diff = 0
samples = 0
first = []
i = -20000
while i <= 20000:
    x = i * 0.001
    a, b = T27.encode(x), ref.encode(x)
    samples += 1
    if a != b:
        grid_diff += 1
        if len(first) < 10: first.append((x, a, b))
    i += 1
print("samples:", samples, "encode diffs:", grid_diff)
for d in first: print("  ", d)

print("\nTOTAL: decode diffs =", len(dec_diff), " rt diffs =", len(rt_diff),
      " boundary diffs =", len(enc_diff), " grid diffs =", grid_diff)
