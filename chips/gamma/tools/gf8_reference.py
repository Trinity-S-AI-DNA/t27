#!/usr/bin/env python3
# Pure-Python GoldenFloat8 reference implementation.
# Format: [S(1) | E(3) | M(4)], bias = 3, EXP_MAX = 7.
# value = (-1)^S * 2^(E - bias) * (1 + M / 2^4)   (normal numbers)
# Round-to-nearest, ties-to-even. Saturate to Inf on overflow.
# Flush subnormals to 0.  E=7,M=0 -> +/-Inf ; E=7,M!=0 -> NaN (0xF1).
#
# Verified bit vectors: 1.0->0x30, 1.5->0x38, 2.0->0x40, -2.5->0xC4.

import math

SIGN_BITS = 1
EXP_BITS = 3
MANT_BITS = 4
BIAS = 3
EXP_MAX = (1 << EXP_BITS) - 1          # 7
MANT_MASK = (1 << MANT_BITS) - 1       # 15

# Special encodings (consistent with rtl_gen/gf8_add.v)
GF8_ZERO = 0x00
GF8_NEG_ZERO = 0x80
GF8_INF_POS = 0x70      # E=7, M=0, S=0
GF8_INF_NEG = 0xF0      # E=7, M=0, S=1
GF8_NAN = 0xF1          # E=7, M!=0, S=1  (per RTL NaN encoding)


def _round_half_even(x: float) -> int:
    """Round to nearest integer, ties to even."""
    fl = math.floor(x)
    frac = x - fl
    if frac > 0.5:
        return fl + 1
    elif frac < 0.5:
        return fl
    else:  # exactly 0.5 -> ties to even
        return fl if (fl % 2 == 0) else fl + 1


def encode(value: float) -> int:
    """Encode an f64 (Python float) into an 8-bit GF8 raw code."""
    # Handle signed zero
    if value == 0.0:
        return GF8_NEG_ZERO if math.copysign(1.0, value) < 0 else GF8_ZERO

    sign = 1 if value < 0.0 else 0
    abs_val = abs(value)

    # NaN input -> NaN
    if math.isnan(abs_val):
        return GF8_NAN

    # Infinity -> +/-Inf
    if math.isinf(abs_val):
        return GF8_INF_NEG if sign else GF8_INF_POS

    # Extract unbiased exponent: 2^e <= abs_val < 2^(e+1)
    exp_unbiased = math.floor(math.log2(abs_val))

    # Normalised significand in [1, 2)
    significand = abs_val / (2.0 ** exp_unbiased)   # in [1, 2)

    # Mantissa: round((significand - 1) * 2^MANT_BITS), ties-to-even
    mant = _round_half_even((significand - 1.0) * (1 << MANT_BITS))

    # Mantissa overflow (rounding carried into the hidden bit)
    if mant == (1 << MANT_BITS):          # 16
        mant = 0
        exp_unbiased += 1

    exp_biased = exp_unbiased + BIAS

    # Exponent underflow (<= 0) -> flush to zero per spec
    if exp_biased <= 0:
        return GF8_NEG_ZERO if sign else GF8_ZERO

    # Exponent overflow -> saturate to +/-Inf
    if exp_biased >= EXP_MAX:
        return GF8_INF_NEG if sign else GF8_INF_POS

    raw = (sign << 7) | (exp_biased << MANT_BITS) | mant
    return raw & 0xFF


def decode(raw: int) -> float:
    """Decode an 8-bit GF8 raw code into an f64 (Python float)."""
    raw &= 0xFF
    sign = (raw >> 7) & 1
    exp_biased = (raw >> MANT_BITS) & 0x07
    mant = raw & MANT_MASK

    # Zero / negative zero
    if exp_biased == 0 and mant == 0:
        return -0.0 if sign else 0.0

    # Subnormal (exp_biased == 0, mant != 0) -> flushed to 0
    if exp_biased == 0:
        return -0.0 if sign else 0.0

    # Special: E == EXP_MAX
    if exp_biased == EXP_MAX:
        if mant == 0:
            return float('-inf') if sign else float('inf')
        return float('nan')

    # Normal number
    exp_unbiased = exp_biased - BIAS
    significand = 1.0 + mant / (1 << MANT_BITS)
    value = math.copysign(significand * (2.0 ** exp_unbiased), -1.0 if sign else 1.0)
    return value


def encode_expected_tests() -> list:
    """Hard-coded exact bit vectors from the canonical spec."""
    cases = [
        (0.0, 0x00, "+0.0"),
        (-0.0, 0x80, "-0.0"),
        (1.0, 0x30, "1.0"),
        (1.5, 0x38, "1.5"),
        (2.0, 0x40, "2.0"),
        (-2.5, 0xC4, "-2.5"),
        (float('inf'), 0x70, "+Inf"),
        (float('-inf'), 0xF0, "-Inf"),
        (float('nan'), 0xF1, "NaN"),
        (1e30, 0x70, "saturation +Inf"),
        (-1e30, 0xF0, "saturation -Inf"),
        (1e-30, 0x00, "flush-to-zero +tiny"),
        (-1e-30, 0x80, "flush-to-zero -tiny"),
        (3.0, 0x48, "3.0"),        # 1.5 * 2^1 -> E=4, M=8
        (0.75, 0x28, "0.75"),      # 1.5 * 2^-1 -> E=2, M=8  (0x2C was wrong)
        (-0.75, 0xA8, "-0.75"),
    ]
    return cases


def run_encode_tests() -> dict:
    results = []
    all_ok = True
    for value, expected, label in encode_expected_tests():
        got = encode(value)
        ok = (got == expected)
        all_ok = all_ok and ok
        results.append({
            "label": label,
            "value": repr(value),
            "expected": f"0x{expected:02X}",
            "got": f"0x{got:02X}",
            "ok": ok,
        })
    return {"all_ok": all_ok, "results": results}


def round_trip_error() -> dict:
    """Max absolute decode(encode(x)) - x error over a sweep."""
    max_abs_err = 0.0
    worst_x = None
    count = 0
    for i in range(-20000, 20001):
        x = i * 0.001
        r = encode(x)
        d = decode(r)
        if math.isnan(d) or math.isinf(d):
            continue
        err = abs(d - x)
        count += 1
        if err > max_abs_err:
            max_abs_err = err
            worst_x = x
    return {"max_abs_error": max_abs_err, "worst_x": worst_x, "samples": count}


if __name__ == "__main__":
    print("=== GF8 encode exact-vector tests ===")
    res = run_encode_tests()
    for r in res["results"]:
        print(f"  {r['label']:20s} value={r['value']:>12} expected={r['expected']} got={r['got']} {'OK' if r['ok'] else 'FAIL'}")
    print(f"  ALL OK: {res['all_ok']}")

    print("\n=== Round-trip absolute error (sweep -20..20 step 0.001) ===")
    err = round_trip_error()
    print(f"  max_abs_error = {err['max_abs_error']}  at x = {err['worst_x']}  samples = {err['samples']}")
