#!/usr/bin/env python3
"""Autonomous GF8 verification translated strictly from gf8.t27 (the normative source).
Encodes/decode per lines 69-175 of chips/gamma/specs/numeric/gf8.t27.
Formats: sign(1) | exp(3, bias=3) | mant(4). EXP_MAX=7 reserved for Inf/NaN.
"""
import re, math, sys

T27 = "/Users/playom/t27/chips/gamma/specs/numeric/gf8.t27"

def extract_table(name):
    src = open(T27).read()
    m = re.search(r'const ' + name + r'\s*:\s*\[256\](?:f32|u8)\s*=\s*\[(.*?)\];', src, re.S)
    assert m, name
    body = m.group(1)
    vals = []
    for tok in re.split(r',\s*', body):
        tok = tok.strip()
        if not tok:
            continue
        if tok == 'F32_INF':
            vals.append(math.inf)
        elif tok == '-F32_INF':
            vals.append(-math.inf)
        elif tok == 'F32_NAN':
            vals.append(math.nan)
        elif tok == '-0.0':
            vals.append(-0.0)
        else:
            vals.append(float(tok))
    assert len(vals) == 256, (name, len(vals))
    return vals

DECODE_TABLE = extract_table("DECODE_TABLE")
CLASS_TABLE = extract_table("CLASS_TABLE")
ROUNDTRIP_TABLE = extract_table("ROUNDTRIP_TABLE")

EXP_BIAS = 3
EXP_MAX = 7
MANT_BITS = 4

def floor_log2(x):
    if x <= 0.0:
        return -128
    e = 0
    while x >= 2.0:
        x /= 2.0; e += 1
    while x < 1.0:
        x *= 2.0; e -= 1
    return e

def round_mantissa(value, exp):
    scale = 16.0
    normalized = value / (2.0 ** exp) - 1.0   # [0,1)
    scaled = normalized * scale              # [0,16)
    low = math.floor(scaled)
    frac = scaled - low
    if frac > 0.5:
        mant = low + 1
    elif frac < 0.5:
        mant = low
    else:
        mant = low if (low % 2 == 0) else low + 1
    return mant

def encode(value):
    if value != value:          # NaN
        return 0xF1
    if value == 0.0:
        return 0x80 if math.copysign(1.0, value) < 0.0 else 0x00
    sign = 1 if value < 0.0 else 0
    abs_val = -value if value < 0.0 else value
    if abs_val == math.inf:
        return 0xF0 if sign else 0x70
    exp_unbiased = floor_log2(abs_val)
    mant = round_mantissa(abs_val, exp_unbiased)
    if mant >= 16:
        mant = 0
        exp_unbiased += 1
    exp_biased = exp_unbiased + EXP_BIAS
    if exp_biased <= 0:
        return 0x80 if sign else 0x00
    if exp_biased >= EXP_MAX:
        return 0xF0 if sign else 0x70
    return (sign << 7) | (exp_biased << MANT_BITS) | mant

def decode(raw):
    sign = (raw >> 7) & 1
    exp_biased = (raw >> MANT_BITS) & 0x07
    mant = raw & 0x0F
    if exp_biased == 0:
        return -0.0 if sign else 0.0
    if exp_biased == 0x07:
        if mant == 0:
            return -math.inf if sign else math.inf
        return math.nan
    exp_unbiased = exp_biased - EXP_BIAS
    value = (1.0 + mant / 16.0) * (2.0 ** exp_unbiased)
    return -value if sign else value

def f32eq(a, b):
    if math.isnan(a) and math.isnan(b):
        return True
    if math.isinf(a) and math.isinf(b):
        return a == b
    return a == b

failures = []
# 1. All 256 roundtrip: encode(decode(raw)) == ROUNDTRIP_TABLE[raw]
for raw in range(256):
    re_raw = encode(decode(raw))
    if re_raw != ROUNDTRIP_TABLE[raw]:
        failures.append(("roundtrip", raw, re_raw, ROUNDTRIP_TABLE[raw], DECODE_TABLE[raw]))
# 2. decode(raw) == DECODE_TABLE[raw]
for raw in range(256):
    d = decode(raw)
    dt = DECODE_TABLE[raw]
    if not f32eq(d, dt):
        failures.append(("decode", raw, d, dt, None))

print("=== exhaustive over all 256 raw codes ===")
print("roundtrip mismatches:", sum(1 for f in failures if f[0]=="roundtrip"))
print("decode mismatches:  ", sum(1 for f in failures if f[0]=="decode"))
for f in failures[:12]:
    print("  ", f)

# 3. Boundary checks
print("\n=== boundary checks ===")
cases = [
    (0.25,   "min normal positive  0.25"),
    (0.2501, "just above min normal"),
    (0.125,  "below min normal -> flush to zero"),
    (0.00390625, "2^-8 -> flush to zero"),
    (15.5,   "max finite 15.5"),
    (15.5001, "just above max -> Inf"),
    (15.75,  "15.75 -> Inf (above 15.5)"),
    (16.0,   "16 -> Inf"),
    (1.0,    "1.0"),
    (1.5,    "1.5"),
]
for v, label in cases:
    print(f"{label:32s} v={v!r:>16} -> raw=0x{encode(v):02X} decode={decode(encode(v))!r}")

# signed zero policy: flush-to-zero BEFORE rounding
print("\n=== flush-to-zero before rounding ===")
for v in [0.1, 0.15, 0.2, 0.24, 0.249, 0.25, -0.249, -0.1]:
    r = encode(v)
    print(f"encode({v!r}) = 0x{r:02X} decode={decode(r)!r} signbit={(r>>7)&1}")

sys.exit(1 if failures else 0)
