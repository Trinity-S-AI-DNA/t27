#!/usr/bin/env python3
# Generate GF8 test vectors JSON from the pure-Python reference (gf8.py).
import json
import math
import gf8

def make_vector(name, value, note=""):
    raw = gf8.encode(value)
    dec = gf8.decode(raw)
    return {
        "name": name,
        "input_f64": value,
        "raw_hex": f"0x{raw:02X}",
        "raw_bin": format(raw, "08b"),
        "decoded": (None if math.isnan(dec) else dec),
        "round_trip_abs_error": (None if math.isnan(dec) else abs(dec - value)),
        "note": note,
    }

vectors = [
    make_vector("plus_zero", 0.0, "canonical +0 -> 0x00"),
    make_vector("minus_zero", -0.0, "canonical -0 -> 0x80"),
    make_vector("one", 1.0, "exact canonical 0x30"),
    make_vector("one_point_five", 1.5, "exact canonical 0x38"),
    make_vector("two", 2.0, "exact canonical 0x40"),
    make_vector("minus_two_point_five", -2.5, "exact canonical 0xC4"),
    make_vector("pos_inf", float("inf"), "overflow -> +Inf 0x70"),
    make_vector("neg_inf", float("-inf"), "overflow -> -Inf 0xF0"),
    make_vector("nan", float("nan"), "NaN -> 0xF1"),
    make_vector("saturate_pos", 1e30, "large positive -> saturate +Inf"),
    make_vector("saturate_neg", -1e30, "large negative -> saturate -Inf"),
    make_vector("flush_pos_tiny", 1e-30, "tiny positive -> flush to 0"),
    make_vector("flush_neg_tiny", -1e-30, "tiny negative -> flush to -0"),
    make_vector("phi", 1.6180339887498949, "golden ratio, round-to-nearest"),
    make_vector("three", 3.0, "1.5*2^1 -> E4 M8 = 0x48"),
    make_vector("point_seven_five", 0.75, "1.5*2^-1 -> E2 M8 = 0x28"),
    make_vector("minus_point_seven_five", -0.75, "-1.5*2^-1 -> 0xA8"),
    make_vector("largest_normal", 15.5, "E6 M15 -> max finite"),
    make_vector("overflow_edge", 16.0, "2^4 -> saturate +Inf"),
]

# Round-to-nearest / ties-to-even probes around a ULP boundary (E2 -> ULP 0.125/2=0.0625)
for i in range(8):
    x = 0.5 * (1 + i * 0.0625)   # sweep 0.5 .. ~1.0 in 1/16 steps of significand
    vectors.append(make_vector(f"round_probe_{i}", x, f"round-to-nearest probe x={x}"))

out = {
    "format": "GF8",
    "layout": "S(1)|E(3)|M(4)",
    "bias": gf8.BIAS,
    "exp_max": gf8.EXP_MAX,
    "rounding": "round-to-nearest, ties-to-even",
    "overflow": "saturate to +/-Inf (0x70/0xF0)",
    "subnormal": "flush to zero",
    "nan_encoding": "0xF1 (S=1,E=7,M!=0) per rtl_gen/gf8_add.v",
    "reference": "pure-Python gf8.py (no goldenfloat binding available)",
    "vectors": vectors,
}

with open("gf8_vectors.json", "w") as f:
    json.dump(out, f, indent=2)
print(f"Wrote {len(vectors)} vectors to gf8_vectors.json")

# Verify exact canonicals
exact = {1.0: 0x30, 1.5: 0x38, 2.0: 0x40, -2.5: 0xC4}
ok = all(gf8.encode(v) == r for v, r in exact.items())
print(f"Canonical exact vectors check: {'ALL OK' if ok else 'FAIL'}")
for v, r in exact.items():
    print(f"  {v} -> 0x{gf8.encode(v):02X} (expected 0x{r:02X})")
