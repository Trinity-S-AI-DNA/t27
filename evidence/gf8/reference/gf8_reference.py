#!/usr/bin/env python3
"""
Pure-Python GoldenFloat GF8 Reference Implementation (Step 1, PR #2).

GF8 format (canonical): [sign:1][exp:3][mant:4] = 8 bits
Exponent bias: 3
Mantissa bits: 4 (implicit 1)

Normalization range: min_normal = 0.25 (E=1), max_normal = 15.5 (E=6, M=15)

Rounding: round-to-nearest, ties-to-even
Overflow: saturate to Inf (0x70/+Inf, 0xF0/-Inf)
Underflow: flush subnormals to zero (values < 0.25 → 0 with sign)

Special encodings:
  zero (positive): 0x00
  zero (negative): 0x80
  inf (positive):  0x70
  inf (negative):  0xF0
  nan:             0xF1 (exp=7, mant!=0, sign=1; 0xF1 = S=1,E=7,M=1)
"""

import struct
import json
from typing import Literal

GF8_BITS = 8
GF8_SIGN_BITS = 1
GF8_EXP_BITS = 3
GF8_MANT_BITS = 4

GF8_BIAS = 3
GF8_EXP_MIN = 0  # biased exponent, zero
GF8_EXP_MAX = 7  # biased exponent, overflow to Inf

# Unbiased exponent range for normals (biased [1, 6] minus bias 3):
GF8_UNBIASED_EXP_MIN = -2  # biased 1 → min normal 0.25
GF8_UNBIASED_EXP_MAX = 3   # biased 6 → max normal 15.5
GF8_MIN_NORMAL = (1.0 + 0.0 / 16.0) * (2.0 ** GF8_UNBIASED_EXP_MIN)
GF8_MAX_NORMAL = (1.0 + 15.0 / 16.0) * (2.0 ** GF8_UNBIASED_EXP_MAX)
assert abs(GF8_MIN_NORMAL - 0.25) < 1e-12
assert abs(GF8_MAX_NORMAL - 15.5) < 1e-12

GF8_SIGN_MASK = 0x80
GF8_EXP_MASK = 0x70
GF8_MANT_MASK = 0x0F

GF8_EXP_SHIFT = 4
GF8_SIGN_SHIFT = 7

Sign: Literal[0, 1] = 0  # positive
Negative: Literal[0, 1] = 1  # negative

import math

def encode_f32_to_raw(x: float) -> int:
    """
    Encode a Python float to a GF8 raw integer.
    
    Uses round-to-nearest ties-to-even on the GF8 grid.
    Overflow saturates to Inf; underflow flushes to zero.
    """
    # Handle NaN first
    if math.isnan(x):
        return 0xF1  # Canonical NaN: S=1, E=7, M=1
    if x == 0.0:
        # Detect -0.0 via signbit
        return 0x80 if math.copysign(1.0, x) < 0.0 else 0x00
    sign = 0 if x > 0.0 else 1
    abs_x = abs(x)

    # Handle infinities
    if math.isinf(abs_x):
        return 0x70 if sign == 0 else 0xF0

    # Flush subnormals to zero: if abs_x < min_normal → 0
    if abs_x < GF8_MIN_NORMAL:
        return 0x80 if sign == 1 else 0x00

    m, e = math.frexp(abs_x)
    # At this point: x = m * 2**e, with 0.5 <= m < 1.0 (m=significand, e=exponent)
    # Scale significand to [1.0, 2.0) and exponent accordingly:
    significand = m * 2.0  # in [1.0, 2.0)
    exponent_frexp = e - 1  # GF8 unbiased exponent is floor(log2(abs_x))

    # Compute GF8 unbiased exponent:
    # GF8 normal value: (1 + mant/16) * 2**E_gf8
    e_gf8 = exponent_frexp

    # Clamp e_gf8 to representable range
    # e_gf8 < GF8_UNBIASED_EXP_MIN → flush to zero (subnormal)
    # e_gf8 > GF8_UNBIASED_EXP_MAX → saturate to Inf
    if e_gf8 < GF8_UNBIASED_EXP_MIN:
        # Values below min normal flush to zero
        return 0x80 if sign == 1 else 0x00
    elif e_gf8 > GF8_UNBIASED_EXP_MAX:
        # Overflow from above: saturation to Inf
        return 0x70 if sign == 0 else 0xF0

    # GF8 biased exponent
    e_biased = e_gf8 + GF8_BIAS

    # Compute mantissa: (significand - 1.0) * 2**GF8_MANT_BITS
    # significand in [1.0, 2.0), so (significand - 1.0) in [0.0, 1.0)
    mant_frac = (significand - 1.0) * (2.0 ** GF8_MANT_BITS)  # [0, 16)

    # Round to nearest integer, ties to even
    mant_int = round(mant_frac)

    # Clamp mantissa
    if mant_int == 16:
        mant_int = 15

    # Assemble GF8 bits
    raw = (sign << GF8_SIGN_SHIFT) | (e_biased << GF8_EXP_SHIFT) | mant_int
    return raw

def decode_raw_to_f32(raw: int) -> float:
    """
    Decode a GF8 raw integer to a Python float.
    """
    sign = (raw >> GF8_SIGN_SHIFT) & 1
    e_biased = (raw >> GF8_EXP_SHIFT) & 0x07
    mant = raw & GF8_MANT_MASK

    # Special: exp = 0 (zero row)
    if e_biased == 0:
        # mant==0 -> signed zero; mant!=0 -> subnormal, flushed to signed zero
        return -0.0 if sign == 1 else 0.0

    # Special: exp = 7 (Inf/NaN row)
    if e_biased == 7:
        if mant == 0:
            return float('inf') if sign == 0 else -float('inf')
        else:
            return float('nan')

    # Normal value
    e_gf8 = e_biased - GF8_BIAS
    value = (1.0 + mant / 16.0) * (2.0 ** e_gf8)
    return -value if sign == 1 else value

def encode_f32_to_raw_roundtrip(x: float) -> tuple[int, float]:
    """Encode then decode, return (raw, decoded)."""
    raw = encode_f32_to_raw(x)
    decoded = decode_raw_to_f32(raw)
    return raw, decoded

# Pre-defined test vectors per lead's canon
EXACT_TEST_VECTORS = [
    (1.0, 0x30),
    (1.5, 0x38),
    (2.0, 0x40),
    (-2.5, 0xC4),
    (0.0, 0x00),
    (-0.0, 0x80),
    (float('inf'), 0x70),
    (-float('inf'), 0xF0),
    (float('nan'), 0xF1),
    (15.5, 0x6F),  # max normal: 0b0_110_1111
    (-15.5, 0xEF),
    (16.0, 0x70),  # saturate to +Inf
    (-16.0, 0xF0),
]

# Additional vectors
ADDITIONAL_TEST_VECTORS = [
    (0.125, 0x00),  # flush to zero
    (-0.125, 0x80),
    (0.25, 0x10),   # min normal: 0b0_001_0000
    (-0.25, 0x90),
    (0.5, 0x20),    # 0b0_010_0000
    (-0.5, 0xA0),
    (3.0, 0x60),    # 0b0_110_0000
    (-3.0, 0xE0),
    (0.75, 0x30),   # 0b0_011_0000
    (-0.75, 0xB0),
    (6.0, 0x68),    # 0b0_110_1000
    (-6.0, 0xE8),
    (7.5, 0x6C),    # 0b0_110_1100
    (-7.5, 0xEC),
    (10.0, 0x6E),   # 0b0_110_1110
    (-10.0, 0xEE),
]

# Combine all test vectors
ALL_TEST_VECTORS = EXACT_TEST_VECTORS + ADDITIONAL_TEST_VECTORS

def validate_reference():
    """
    Validate the pure-Python reference against the exact bit encodings from the lead.
    """
    errors = []
    for x, expected_raw in EXACT_TEST_VECTORS:
        raw, decoded = encode_f32_to_raw_roundtrip(x)
        if raw != expected_raw:
            errors.append(f"FAIL: {x!r} -> expected 0x{expected_raw:02X}, got 0x{raw:02X}")
        # Also verify decode roundtrip correctness (NaN-safe)
        decoded2 = decode_raw_to_f32(raw)
        nan_decoded = math.isnan(decoded)
        nan_decoded2 = math.isnan(decoded2)
        if nan_decoded != nan_decoded2:
            errors.append(f"FAIL: roundtrip NaN mismatch for raw 0x{raw:02X}: {decoded!r} vs {decoded2!r}")
        elif not nan_decoded and decoded != decoded2:
            errors.append(f"FAIL: roundtrip mismatch for raw 0x{raw:02X}: {decoded!r} vs {decoded2!r}")
        # Zero sign check (IEEE semantics: 0.0 == -0.0, so compare bits)
        if not nan_decoded and decoded == 0.0 and decoded2 == 0.0:
            sb1 = math.copysign(1.0, decoded)
            sb2 = math.copysign(1.0, decoded2)
            if sb1 != sb2:
                errors.append(f"FAIL: roundtrip zero sign mismatch for raw 0x{raw:02X}")
    return errors

def main():
    """
    Run validation and print results.
    """
    errors = validate_reference()
    if errors:
        print("VALIDATION FAILED:")
        for err in errors:
            print(f"  {err}")
        return 1
    else:
        print("VALIDATION PASSED: all exact bit encodings match lead's canon.")
        print("\nExact bit encodings:")
        for x, raw in EXACT_TEST_VECTORS:
            print(f"  {x:6.6g} → 0x{raw:02X}")
        return 0

if __name__ == "__main__":
    import sys
    sys.exit(main())
