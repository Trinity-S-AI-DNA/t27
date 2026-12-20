#!/usr/bin/env python3
"""Compare two screenshots of the terminal area for visual regression.

Usage: screenshot-diff.py <before.png> <after.png> [x,y,w,h]
  region: "x,y,w,h" — defaults to full image comparison
Output: JSON with verdict and pixel difference stats.
"""

import json
import sys
import struct


def load_png_basic(path):
    """Minimal PNG reader — enough to extract raw RGB pixels."""
    import zlib
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"Not a PNG: {path}")
    pos = 8
    width = height = bit_depth = color_type = None
    idat_chunks = []
    while pos < len(data):
        length = struct.unpack(">I", data[pos:pos+4])[0]
        pos += 4
        chunk_type = data[pos:pos+4]
        pos += 4
        chunk_data = data[pos:pos+length]
        pos += length + 4
        if chunk_type == b"IHDR":
            width, height, bit_depth, color_type = struct.unpack(">IIBB", chunk_data[:13])
        elif chunk_type == b"IDAT":
            idat_chunks.append(chunk_data)
    if width is None:
        raise ValueError("No IHDR chunk")
    compressed = b"".join(idat_chunks)
    raw = zlib.decompress(compressed)
    if color_type == 6:
        bytes_per_pixel = 4
    elif color_type == 2:
        bytes_per_pixel = 3
    else:
        raise ValueError(f"Unsupported color type: {color_type}")
    stride = width * bytes_per_pixel
    pixels = []
    offset = 0
    for y in range(height):
        filter_byte = raw[offset]
        offset += 1
        line = raw[offset:offset + stride]
        offset += stride
        if color_type == 6:
            for i in range(0, stride, 4):
                r, g, b, a = line[i:i+4]
                pixels.append((r, g, b, a))
        else:
            for i in range(0, stride, 3):
                r, g, b = line[i:i+3]
                pixels.append((r, g, b, 255))
    return width, height, pixels


def compare(before_path, after_path, region=None):
    bw, bh, bp = load_png_basic(before_path)
    aw, ah, ap = load_png_basic(after_path)
    if (bw, bh) != (aw, ah):
        return {"verdict": "SIZE_MISMATCH", "before": f"{bw}x{bh}", "after": f"{aw}x{ah}"}
    if region:
        x, y, w, h = region
        def crop(pixels, w, h, x, y, rw, rh):
            cropped = []
            for py in range(y, min(y + rh, h)):
                for px in range(x, min(x + rw, w)):
                    cropped.append(pixels[py * w + px])
            return cropped
        bp = crop(bp, bw, bh, x, y, w, h)
        ap = crop(ap, aw, ah, x, y, w, h)
        w_out, h_out = w, h
    else:
        w_out, h_out = bw, bh
    diff_count = 0
    total = len(bp)
    max_diff = 0
    channel_diffs = {"r": 0, "g": 0, "b": 0, "a": 0}
    for p1, p2 in zip(bp, ap):
        d = sum(abs(c1 - c2) for c1, c2 in zip(p1, p2))
        if d > 0:
            diff_count += 1
            max_diff = max(max_diff, d)
            channel_diffs["r"] += abs(p1[0] - p2[0])
            channel_diffs["g"] += abs(p1[1] - p2[1])
            channel_diffs["b"] += abs(p1[2] - p2[2])
            channel_diffs["a"] += abs(p1[3] - p2[3])
    pct = (diff_count / total * 100) if total else 0
    if diff_count == 0:
        verdict = "PASS"
    elif pct < 0.1:
        verdict = "MINOR_DIFF"
    else:
        verdict = "FAIL"
    return {"verdict": verdict, "diff_pixels": diff_count, "total_pixels": total,
            "diff_percent": round(pct, 4), "max_diff": max_diff, "channel_diffs": channel_diffs}


def main():
    if len(sys.argv) < 3:
        print(f"Usage: {sys.argv[0]} <before.png> <after.png> [x,y,w,h]", file=sys.stderr)
        sys.exit(1)
    before = sys.argv[1]
    after = sys.argv[2]
    region = None
    if len(sys.argv) > 3:
        parts = sys.argv[3].split(",")
        region = tuple(int(p) for p in parts)
    result = compare(before, after, region)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
