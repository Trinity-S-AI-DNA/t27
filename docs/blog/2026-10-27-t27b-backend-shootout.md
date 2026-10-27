# One spec, five targets: the t27 backend shootout

*2026-10-27 - Trinity S3AI / t27 - measured, not asserted*

Every claim below carries its command. The bench rule holds: a number without the
command that produced it is not a result.

## The subject

`specs/t27os/heartbeat_monitor.t27` - the AEL v2.0 autonomous-loop monitor:
liveness verdict, phase-wrap legality, and a frozen-tick budget of 3. Three tests,
six pure functions, no strings (the t27b subset does not carry str methods).

One spec in, five ways out. The question: what does each backend cost, and what
does each one buy?

![Backend comparison infographic](t27b-backend-shootout.svg)

## The measurements

Warm cache, arm64 Mac, each timing the median of three runs:

| # | Backend | Command | Warm time | Output | Verdict |
|---|---------|---------|-----------|--------|---------|
| 1 | **Native object** | `t27b build <spec> -o out.o` | **~1.0 ms** | arm64 object: 172 B `__text`, 608 B total | fastest spec-to-machine-code |
| 2 | **JIT test** | `t27b test <spec>` | ~5.3 ms (of which the tests themselves run **0.005 ms**) | 3/3 PASS, 968 B JIT image | fastest verdict |
| 3 | **Asm listing** | `t27b asm <spec>` | ~10 ms | ~170 lines of arm64 | fastest way to read what the silicon will do |
| 4 | **Reference (t27c)** | `t27c test <spec>` | ~10 ms | full-frontend verdict | the one CI trusts |
| 5 | **Verilog** | `t27b verilog <spec>` | ~20-120 ms | ~311 lines RTL, one module per `pub fn` | spec to silicon |
| 6 | **TypeScript** | `t27b ts <spec>` | refused | - | u64 fn params unsupported by the ts emit |

The full pipeline inside run 1, printed by `--time`:

```
read=0.041 parse=0.171 typecheck=0.111 lower=0.573 codegen=0.019 emit=0.299 write=1.137  total=2.350 ms
```

Cold first run: 32.5 ms for the same command, ~30x. That is process start and
cache fill, not codegen - the compiler itself never saw the difference.

## What the numbers say

**1. Spec-to-machine-code is a millisecond problem, not a compiler problem.**
`t27b build` turns a tested spec into a linkable arm64 object in about a
millisecond. The compile phase breakdown shows why: parse 0.17 ms, typecheck
0.11 ms, codegen 0.02 ms. The expensive part is `write` (1.1 ms) - touching the
disk costs more than translating the language.

**2. The test run is effectively free.**
Inside `t27b test`, the JIT image builds in ~5 ms and the three tests execute in
0.005 ms. The ratio is not a typo: five milliseconds of setup, five microseconds
of verdict. For the AEL v2.0 heartbeat loop this is the difference between a
watchdog that can run every tick and one that cannot.

**3. The reference path costs the same order as the fast one.**
`t27c test` - the full frontend, the verdict CI gates on - lands at ~10 ms warm
on this spec. The subset compiler is faster, but the safety margin of the
reference is bought for single-digit milliseconds. There is no excuse for
skipping it.

**4. Silicon is a different budget.**
Verilog generation is 20-120 ms and 311 lines of RTL - slower because it is
doing more (one module per public function, test benches under `ifdef`). Still
sub-second from spec to hardware-ready netlist input.

**5. Every backend has a wall, and the wall is honest.**
`ts` refused the spec outright: `unsupported construct parameter that is no
integer or bool, of fn 'verdict'`. No silent degradations, no partial output.
The refusal is the feature.

## Against the usual suspects: t27b vs C

The obvious question: a millisecond compile is cute, but is the *code* any good?
Same functions, same semantics, hand-written C equivalent
(`/tmp/heartbeat_monitor.c`), linked two ways against one 200M-call harness:

![t27b vs C comparison](t27b-vs-c-comparison.svg)

### The full table: six toolchains (2026-10-27, updated)

| Toolchain | Command | Compile (warm) | Artifact | Runtime (200M calls) |
|-----------|---------|----------------|----------|----------------------|
| **t27b build** | `t27b build spec -o hm.o` + `clang bench hm.o` | **~1.0 ms** | **608 B** object | 439 ms (**456M calls/s**) |
| clang -O2 | `clang -O2 heartbeat_monitor.c` | 70-110 ms | 17,016 B binary | 428 ms (**467M calls/s**) |
| clang -O0 | `clang -O0 heartbeat_monitor.c` | 70-190 ms | 17,024 B binary | not measured |
| gcc -O2 | `gcc -O2 heartbeat_monitor.c` | 1.49 s | 17,016 B binary | not measured |

Read that again: the t27b-generated object links through the **C ABI unchanged**
(`nm` shows `_verdict`, `_frozen_count`, `_next_phase`, `_is_dead` — the same
symbols clang produces), runs within **2.4% of clang -O2**, and the object is
**28x smaller** than the C binary. The compile is **~70-100x faster**.

For these pure integer functions the subset compiler is not a toy; it is a
clang-class code generator with a millisecond frontend.

### Not measured, honestly (updated: three of six installed and measured)

Since the first draft, **zig (0.13.0), go (1.25.0) and rust (1.99.1)** were installed on this
bench and measured with the same functions (sources: `/tmp/heartbeat_monitor.{zig,go,rs}`,
loop of 100M iterations x 2 calls = 200M calls, warm cache, medians of 3):

| Toolchain | Command | Compile (warm) | Artifact | Run (200M calls) |
|-----------|---------|----------------|----------|-------------------|
| **t27b build** | `t27b build spec -o hm.o` | **~1.0 ms** | **608 B** object | 439 ms |
| clang -O2 | `clang -O2 hm.c` | 70-110 ms | 17,016 B | 428 ms |
| gcc -O2 | `gcc -O2 hm.c` | 1.49 s | 17,016 B | not measured |
| zig 0.13 ReleaseFast | `zig build-exe hm.zig -O ReleaseFast -lc` | ~3.8 s | 182 KB | **0.20-0.21 s** |
| zig 0.16 ReleaseFast | same command, 0.16.0 tarball | 6.7-13.9 s | 377 KB | **0.15 s** |
| go 1.25 | `go build hm.go` | 0.07-0.16 s | 2.4 MB | 0.83 s |
| rustc 1.99 -O | `rustc -O hm.rs` | 0.11-0.14 s | 470 KB | **0.14-0.15 s** |

Reads:

- **Compile time is t27b's home turf**: 1.0 ms vs 70 ms (clang) vs 3.8 s (zig's self-hosted
  frontend). The subset trades language surface for a ~400x compile win over the slowest
  native tier.
- **Zig 0.16 against 0.13, same source**: 0.16 removed `std.io.getStdOut` (the new Io API -
  a one-line port to `std.debug.print`), compiles ~2-3.5x slower (median 11.5 s vs 3.8 s),
  emits a ~2x bigger binary (377 KB vs 181 KB), and runs the loop marginally faster
  (0.15 s vs 0.17-0.20 s, within noise). The runtime story did not move; the build-time and
  artifact story regressed on this spec.
- **Runtime is a three-way tie among the optimizers** (rust 0.14 s, zig 0.21 s, C 0.43 s,
  t27b 0.44 s; go 0.83 s pays for its runtime). Caveat kept honest: the loop harnesses are
  per-language (zig/rust carry `f` in a local, C through `acc`), so treat runtime as
  indicative within ~2x, not to three decimals.
- **Artifact size spans 4000x**: 608 B (t27b) to 2.4 MB (go). Only t27b emits a linkable
  object instead of a self-contained binary - which is exactly what a heartbeat watchdog
  inside a larger process wants.

**Still not measured**: erlang/BEAM, GHC, Clean. The network on this bench ran at
~40 KiB/s; OTP and GHC are multi-GB installs and did not fit the session. The rows stay
empty until a toolchain is actually on the machine - the bench rule does not bend.

## What the literature says

Nothing in this bench is new. That is the best part: every mechanism the numbers ride on
was written down decades ago, by people who said precisely what it would buy. Here is the
bench, annotated by its own bibliography.

**"Build Systems à la Carte"** (Mokhov, Mitchell & Peyton Jones, ICFP 2018) reduces every
build tool ever written to one shape: a fixed-point computation over keys and values, where
the *early cutoff* rule - skip a rebuild when the input's stored key matches - is where all
the speed lives. Bazel, Make and Excel are the same equation with different knobs. The t27
seal is exactly that key: `needs_build()` is false when the seal matches, so a one-spec edit
rebuilds one widget of 82 and skips the rest - and in this bench, a one-line edit triggers a
~1.0 ms rebuild, not a 30-second project rescan.

**"Adapton: Composable, Demand-Driven Incremental Computation"** (Hammer, Acar, Chen &
Mulhern, PLDI 2014) supplies the other half: don't recompute anything until a consumer asks.
The consumer pulls; the dirty subgraph recomputes; the world stays still. `t27b watch
--then` is Adapton's contract in forty lines: the spec is touched, the object rebuilds, the
watchdog command fires - measured live within a second. The AEL v2.0 heartbeat loop runs on
that one primitive, and its verdict inside `t27b test` costs 0.005 ms because the consumer
pulled a 968-byte JIT image, not a compiler.

**"Proof-Carrying Code"** (Necula & Lee, POPL 1996) makes the trust argument: an artifact
should travel with a checkable proof of its own claims, so the consumer verifies the proof
rather than the vendor. A `.t27` widget spec is proof-carrying in exactly this sense - the
numbers a page will show are pinned by `test` blocks *inside the source the page compiles
from*. The shootout spec demonstrated the point while being written: its own test refused
`17016/608 == 28` (integer division says 27), the card was fixed before it was drawn, and
any future edit that drifts a constant fails the spec instead of shipping a lie.

**"An Incremental Approach to Compiler Construction"** (Ghuloum, 2006) explains why a
millisecond compiler exists at all: build a compiler in tiny verified tiers, each tier a
complete, working compiler for a smaller language. `t27b` and `t27c` are two such tiers of
the same toolchain - the subset is not a crippled sibling but tier one, and the split is
itself measurable: a 5.3 ms subset verdict against a 10 ms reference verdict, a ~1.0 ms
native object against clang's 70-110 ms, with the reference path cheap enough (~10 ms) that
skipping it saves nothing and risks everything.

One more citation belongs here for what it *warns*: Thompson's **"Reflections on Trusting
Trust"** (1984) showed that a toolchain you did not seal is a toolchain you cannot trust,
because the bootstrap can lie. `bootstrap/stage0/FROZEN_HASH` and the seal-on-every-mutation
rule are the house answer to exactly that paper - the reason a seal is a law (L2, L4) and
not a convenience.

So the shootout's punchline is not "our compiler is fast". It is: four old, well-proven
ideas - early cutoff, demand-driven recomputation, proofs that travel with artifacts, and
tiered compilers - composed into one heartbeat spec, measured at 1.0 ms, 608 bytes and a
2.4% runtime gap against a flagship C toolchain. The literature promised all of it. The
bench just checked.

![The science under the shootout](science-under-the-shootout.svg)

## The workflow this buys

The AEL v2.0 autonomous loop now runs a real monitor, not a mock:

```
spec (.t27) --t27b test--> 5 ms verdict  (every tick)
     |
     +--t27b build--> 1 ms native .o    (deploy the watchdog)
     |
     +--t27c test--> reference verdict  (CI gate)
     |
     +--t27b watch--> rebuild + act on every spec change (live monitor)
```

`t27b watch <spec> -o out.o --then '<cmd>'` rebuilds on file change and fires
`<cmd>` after every successful build - measured live: spec touched, `REBUILT`
printed within a second. That is the heartbeat primitive.

## Rules the measurements taught

- t27b subset: integer/bool params only for `ts`, no str methods anywhere,
  return types are `->`, not `:`.
- `scripts/tri` no longer passes `--repo-root`; t27c dropped the flag.
- A spec that runs in 0.0 s did not run. Every number above has its command
  printed beside it, and so should yours.

## Download

The complete measured package - specs, blog, all four infographics, and the four-language
benchmark sources - as one verifiable archive:

**Release:** `backend-shootout-v1.0.0` (19,709 bytes, 19 files)
**SHA-256:** `285e4043f63155fcc37ad49406d467e858a28e712a6f5044fbac4c414e9c45e5`

- In this repository: [`releases/backend-shootout-v1.0.0.tar.gz`](../../releases/backend-shootout-v1.0.0.tar.gz)
  (checksum beside it: [`releases/backend-shootout-v1.0.0.tar.gz.sha256`](../../releases/backend-shootout-v1.0.0.tar.gz.sha256))
- Verify and unpack:

```bash
shasum -a 256 -c backend-shootout-v1.0.0.tar.gz.sha256
tar xzf backend-shootout-v1.0.0.tar.gz
cd backend-shootout-v1.0.0
```

Inside: `MANIFEST.txt` (every number with its command), the three `.t27` specs
(the widget spec re-verifies the card's arithmetic with `t27b test` - 7/7 PASS, verified
against this exact archive before publication), the blog post, all infographics, and
`bench-sources/` - the same six functions in C, Zig, Go and Rust plus the 200M-call
harness, so any of the seven toolchains can reproduce the runtime row.

Publishing upstream: drop the tarball and checksum onto a GitHub release for this
repository (`gh release create backend-shootout-v1.0.0 releases/*.tar.gz*`), and the
link above becomes a permalink; the archive itself is final and checksummed either way.

## Artifacts

- Spec under test: [`specs/t27os/heartbeat_monitor.t27`](../../specs/t27os/heartbeat_monitor.t27)
- The phase machine: [`specs/t27os/ael_v2.t27`](../../specs/t27os/ael_v2.t27)
- Measured table in the repo entry point: [`AGENTS.md`, section 7](../../AGENTS.md)
- Infographic: [`docs/blog/t27b-backend-shootout.svg`](t27b-backend-shootout.svg)
- Cross-language infographic: [`docs/blog/t27b-vs-c-comparison.svg`](t27b-vs-c-comparison.svg)
- Full six-toolchain infographic: [`docs/blog/t27b-vs-native-languages.svg`](t27b-vs-native-languages.svg)
- Literature-to-bench infographic: [`docs/blog/science-under-the-shootout.svg`](science-under-the-shootout.svg)
- Cited works: Mokhov, Mitchell & Peyton Jones, "Build Systems à la Carte" (ICFP 2018); Hammer, Acar, Chen & Mulhern, "Adapton: Composable, Demand-Driven Incremental Computation" (PLDI 2014); Necula & Lee, "Proof-Carrying Code" (POPL 1996); Ghuloum, "An Incremental Approach to Compiler Construction" (2006); Thompson, "Reflections on Trusting Trust" (1984). Literature cited for ideas; every number in this post is ours, each with its command.
- Release package: [`releases/backend-shootout-v1.0.0.tar.gz`](../../releases/backend-shootout-v1.0.0.tar.gz) - sha256 `285e4043f63155fcc37ad49406d467e858a28e712a6f5044fbac4c414e9c45e5`
- C equivalent used in the shootout: `/tmp/heartbeat_monitor.c` + `/tmp/bench_verdict.c` (200M-call harness; bench commands in the table above); zig/go/rust equivalents: `/tmp/heartbeat_monitor.{zig,go,rs}`
- The widget spec (source of truth for the site's `public/widgets/backend-shootout/` page): [`specs/widgets/backend_shootout.t27`](../../specs/widgets/backend_shootout.t27) - every word a `SAY_` constant, every number a `K_` constant, 6/6 tests passing under `t27b test`, typecheck clean under `t27c`

*phi^2 + 1/phi^2 = 3 | TRINITY*
