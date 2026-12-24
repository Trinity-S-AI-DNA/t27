#!/usr/bin/env python3
"""Parse Icarus VCD, extract uart_txd transitions with timestamps.

Used as a diagnostic tool (not on the T27 verification critical path).
Reads VCD written by tb_ax7203_full.v.
"""
import sys

VCD = sys.argv[1] if len(sys.argv) > 1 else 'tb_ax7203_full.vcd'

# Signal id -> name
names = {}
ids = {}
time_ps = 0
series = {}  # name -> list of (time_ps, value)
cur = {}

with open(VCD) as f:
    in_defs = True
    for raw in f:
        line = raw.strip()
        if not line:
            continue
        if in_defs:
            if line.startswith('$var'):
                parts = line.split()
                # $var <type> <size> <id> <name> [range] $end
                sid = parts[3]
                sname = parts[4]
                if sname not in names:
                    names[sid] = sname
            elif line.startswith('$enddefinitions'):
                in_defs = False
            continue

        if line.startswith('#'):
            try:
                time_ps = int(line[1:])
            except ValueError:
                pass
            continue

        if line.startswith('b'):
            # b<val> <id>
            parts = line.split()
            val = parts[0][1:]
            sid = parts[1]
            if sid in names:
                series.setdefault(names[sid], []).append((time_ps, val))
            continue

        if line in ('$dumpall', '$dumpvars', '$end', '$dumpon', '$dumpoff'):
            continue

        if len(line) >= 2 and line[0] in '01xzXZ':
            sid = line[1:]
            if sid in names:
                series.setdefault(names[sid], []).append((time_ps, line[0]))
            continue


def show(name, limit=60):
    ev = series.get(name, [])
    print(f"\n=== {name}: {len(ev)} value events ===")
    prev = None
    transitions = 0
    for t, v in ev:
        if prev is not None and v != prev:
            transitions += 1
        prev = v
        if transitions <= limit:
            print(f"  t={t/1000.0:12.3f} ns  {v}")
    print(f"  total transitions: {transitions}")
    return transitions


for sig in ('uart_txd', 'tx_active', 'tx_shift', 'bit_idx', 'rst_n'):
    show(sig)

# UART decode at 160000 baud -> bit period = 6250 ns
BIT_NS = 6250.0
tx = series.get('uart_txd', [])
if tx:
    # Build a value timeline
    timeline = [(t / 1000.0, v) for t, v in tx]
    # Sample at mid-bit
    print("\n=== UART decode attempt (mid-bit sampling, bit=6250ns) ===")
    # find first falling edge after reset release
    start_t = None
    prev_v = None
    for t, v in timeline:
        if prev_v == '1' and v == '0' and t > 100:
            start_t = t
            break
        prev_v = v
    if start_t is None:
        print("  no falling edge found -> NO START BIT")
    else:
        print(f"  first falling edge at t={start_t:.3f} ns")
        def sample(t):
            val = timeline[0][1]
            for tt, v in timeline:
                if tt <= t:
                    val = v
                else:
                    break
            return val
        bytes_out = []
        t = start_t + BIT_NS / 2.0
        for n in range(20):
            bits = []
            for b in range(10):
                bits.append(sample(t + b * BIT_NS))
            if bits[0] != '0':
                print(f"  frame {n}: no start bit at t={t:.1f} -> stop")
                break
            data = ''
            for b in range(1, 9):
                data += bits[b] if bits[b] in '01' else 'x'
            stop = bits[9]
            if stop != '1':
                print(f"  frame {n}: bad stop bit {stop} at t={t:.1f}")
            else:
                print(f"  frame {n}: start=0 data={data} (0x{int(data,2):02X}) stop=1")
                bytes_out.append(int(data, 2))
            t += 10 * BIT_NS
        print(f"  decoded bytes: {[hex(b) for b in bytes_out]}")
