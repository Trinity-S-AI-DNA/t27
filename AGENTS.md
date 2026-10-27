# AGENTS — Trinity S³AI / t27

This file is the **repository entry point** for humans and coding agents. It summarizes **where law lives** and **how to work safely** in this tree.

---

## 1. Read first (constitutional stack)

| Order | File | Role |
|------:|------|------|
| 1 | [`SOUL.md`](SOUL.md) | **Canonical** constitution (language policy, TDD mandate, validation). |
| 2 | [`docs/nona-03-manifest/SOUL.md`](docs/nona-03-manifest/SOUL.md) | Expanded reference; if it conflicts with root `SOUL.md`, **root wins**. |
| 3 | [`docs/T27-CONSTITUTION.md`](docs/T27-CONSTITUTION.md) | **SSOT-MATH**, **LANG-EN**, **DOCS-TREE** (where `docs/` files may live). |
| 4 | [`NOW.md`](NOW.md) + [`docs/coordination/TASK_PROTOCOL.md`](docs/coordination/TASK_PROTOCOL.md) | Multi-agent coordination, locks, anchor issue. |
| 5 | [`OWNERS.md`](OWNERS.md) | Domain ownership; each major directory may have its own `OWNERS.md`. |

Supporting: [`CONTRIBUTING.md`](CONTRIBUTING.md), [`SECURITY.md`](SECURITY.md), [`architecture/ADR-004-language-policy.md`](architecture/ADR-004-language-policy.md).

---

## 2. Agent model (27-letter alphabet)

- **Documentation map:** [`docs/README.md`](docs/README.md) — where first-party docs live (`agents/`, `coordination/`, `nona-01..03/`, `clara/`).
- **Full alphabet and roles:** [`docs/agents/AGENTS_ALPHABET.md`](docs/agents/AGENTS_ALPHABET.md) — canon for T, N, P, C, B, etc.
- **Operational agent specs (e.g. watchdogs, schemas):** [`docs/agents/AGENTS.md`](docs/agents/AGENTS.md) — complements the alphabet; not a second constitution.

Use **domain directories**, not “one folder per agent.” Primary contact for a path is the **Primary** listed in the nearest `OWNERS.md`.

---

## 3. Non-negotiables for changes

1. **Specs are source of truth** — behavior belongs in `.t27` / `.tri`; generated `gen/` output is not hand-edited (except documented exceptions).
2. **TDD inside specs** — new or changed specs need `test`, `invariant`, and/or `bench` where SOUL requires it.
3. **English + ASCII** — first-party Markdown and source comments per **LANG-EN** and **ADR-004**; grandfathered paths only in [`docs/.legacy-non-english-docs`](docs/.legacy-non-english-docs).
4. **No new Python on the verification critical path** — see **SSOT-MATH** and [`docs/nona-02-organism/TZ-T27-001-NO-PYTHON-CRITICAL-PATH.md`](docs/nona-02-organism/TZ-T27-001-NO-PYTHON-CRITICAL-PATH.md).
5. **Issue gate** — PRs should link issues (`Closes #N`) where project policy requires it.
6. **Ring / gold work** — follow [`docs/nona-01-foundation/GOLDEN-RINGS-CANON.md`](docs/nona-01-foundation/GOLDEN-RINGS-CANON.md) for parser/compiler/spec changes; compiler seal path: `bootstrap/stage0/FROZEN_HASH`.

---

## 4. Layout reminders (after repo hygiene refactors)

- **Core:** `specs/`, `compiler/`, `bootstrap/`, `gen/`, `conformance/`, `tests/`.
- **Non-core services & tooling:** `contrib/backend/`, `contrib/portable-claude-setup/`.
- **Vendored / datasets / upstream:** `external/` (e.g. OpenCode submodule, `external/kaggle/`).

---

## 5. Law Reference

The seven **Invariant Laws (L1–L8)** are defined in [`docs/T27-CONSTITUTION.md`](docs/T27-CONSTITUTION.md#2--invariant-laws-never-change-without-constitutional-amendment):

| Law | Name | Legacy alias | Summary |
|-----|------|-------------|---------|
| **L1** | TRACEABILITY | ISSUE-GATE | No code merged without `Closes #N` |
| **L2** | GENERATION | NO-HAND-EDIT-GEN | Files under `gen/` are generated; edit specs instead |
| **L3** | PURITY | SOUL-ASCII | Source files must be ASCII-only with English identifiers |
| **L4** | TESTABILITY | TDD-MANDATE | Every `.t27` spec must contain `test`/`invariant`/`bench` |
| **L5** | IDENTITY | PHI-IDENTITY | φ² = φ + 1; φ² + φ⁻² = 3; IEEE f64 checks use tolerance |
| **L6** | CEILING | TRINITY-SACRED | `FORMAT-SPEC-001.json` + `gf16.t27` are numeric SSOT |
| **L7** | UNITY | NO-NEW-SHELL | No new `*.sh` on critical path; use `tri`/`t27c` |

**Law Priority:** L1 > L2 > L3 > L4 > L5 > L6 > L7 > L8 (Asimov-style hierarchy)

---

## 6. Cursor / automation

- Rule file: [`.cursor/rules/t27-ssot-math.mdc`](.cursor/rules/t27-ssot-math.mdc) — keep in sync with **SSOT-MATH** and this entry point.

---

## 7. t27b backends and measured pipeline (2026-10-27)

`t27b` (`./target/release/t27b`) is the subset JIT/native compiler: one `.t27` spec, several backends.
Measured on `specs/t27os/heartbeat_monitor.t27` (3 tests), warm cache, this Mac:

| Backend | Command | Warm time | Output | Status on heartbeat_monitor |
|---------|---------|-----------|--------|------------------------------|
| JIT test | `t27b test <spec>` | ~5.3 ms total (run 0.005 ms) | pass/fail verdict | 3/3 PASS; 242 words (968 B) JIT image |
| Native object | `t27b build <spec> -o out.o` | ~0.9-1.1 ms | arm64 object, 172 B `__text`, 608 B object | works |
| Asm listing | `t27b asm <spec>` | ~10 ms | arm64 assembly, ~170 lines | works |
| Verilog | `t27b verilog <spec>` | ~20-120 ms | ~311 lines, one module per pub fn | works |
| TypeScript | `t27b ts <spec>` | - | - | refuses non-integer/bool fn params (u64 fns unsupported) |

Reference path: `t27c test <spec>` (~10 ms warm process time) — the full-frontend verdict; t27b is the fast subset.
Cold first run is ~30x slower (t27b build 32.5 ms) — process start and cache, not codegen.

### t27b vs native languages (measured 2026-10-27, same heartbeat functions, 200M-call harness)

| Toolchain | Compile (warm) | Artifact | Run (200M calls) |
|-----------|----------------|----------|-------------------|
| `t27b build` | **~1.0 ms** | **608 B** object | 0.44 s (456M calls/s) |
| `clang -O2` | 70-110 ms | 17 KB | 0.43 s |
| `gcc -O2` | 1.49 s | 17 KB | not measured |
| zig 0.13 ReleaseFast | ~3.8 s | 182 KB | 0.20-0.21 s |
| zig 0.16 ReleaseFast | 6.7-13.9 s | 377 KB | 0.15 s |
| go 1.25 | 70-160 ms | 2.4 MB | 0.83 s |
| rustc 1.99 -O | 110-140 ms | 470 KB | 0.14-0.15 s |

The t27b object links via the C ABI unchanged (same `_verdict` / `_frozen_count` symbols clang emits). Compile time is t27b's home turf (~400x faster than zig, ~70x than clang); runtime is a three-way optimizer tie (rust/zig/C) with t27b within 2.4% of C. Zig/go/rust were installed on this bench for the measurement (HOMEs in /tmp); runtime comparisons are indicative within ~2x (per-language loop harness). Still not measured: erlang/BEAM, GHC, Clean (multi-GB installs vs a 40 KiB/s network — rows stay empty, bench rule). Blog: `docs/blog/2026-10-27-t27b-backend-shootout.md`, infographics `t27b-vs-c-comparison.svg` + `t27b-vs-native-languages.svg`.

Rules learned (keep following them):
- t27b subset: no str methods, fn return types use `->`, params are integers/bools only for `ts`.
- `scripts/tri` no longer passes `--repo-root` (t27c dropped the flag); `tri test` / `tri typecheck` pass args through.
- `t27b watch <spec> -o out.o --then '<cmd>'` rebuilds on file change and runs `<cmd>` after a successful build — the canonical live-monitor primitive for AEL v2.0 heartbeats.
- AEL v2.0 monitor law: `specs/t27os/heartbeat_monitor.t27` (liveness, frozen-tick budget 3, phase-wrap legality) and `specs/t27os/ael_v2.t27` (phase state machine, marker codes).

Blog write-up with the comparison infographic: [`docs/blog/2026-10-27-t27b-backend-shootout.md`](docs/blog/2026-10-27-t27b-backend-shootout.md).

---

**φ² + 1/φ² = 3 | TRINITY**

---

## 5. Law Reference

The seven **Invariant Laws (L1–L8)** are defined in [`docs/T27-CONSTITUTION.md`](docs/T27-CONSTITUTION.md#2--invariant-laws-never-change-without-constitutional-amendment):

| Law | Name | Legacy alias | Summary |
|-----|------|-------------|---------|
| **L1** | TRACEABILITY | ISSUE-GATE | No code merged without `Closes #N` |
| **L2** | GENERATION | NO-HAND-EDIT-GEN | Files under `gen/` are generated; edit specs instead |
| **L3** | PURITY | SOUL-ASCII | Source files must be ASCII-only with English identifiers |
| **L4** | TESTABILITY | TDD-MANDATE | Every `.t27` spec must contain `test`/`invariant`/`bench` |
| **L5** | IDENTITY | PHI-IDENTITY | φ² = φ + 1; φ² + φ⁻² = 3; IEEE f64 checks use tolerance |
| **L6** | CEILING | TRINITY-SACRED | `FORMAT-SPEC-001.json` + `gf16.t27` are numeric SSOT |
| **L7** | UNITY | NO-NEW-SHELL | No new `*.sh` on critical path; use `tri`/`t27c` |

**Law Priority:** L1 > L2 > L3 > L4 > L5 > L6 > L7 > L8 (Asimov-style hierarchy)

