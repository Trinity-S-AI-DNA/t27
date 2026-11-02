# t27b at 100% and the T27 TECH TREE -- plan of 2026-11-02

> **What this is.** A plan, not a receipt. It answers four owner requests of 2026-11-02:
> (1) a plan for a 100% t27b release, with every speedup compared against zig, gcc,
> clang and rustc; (2) every direction where t27's strengths pay, and how t27 evolves
> through a TECH TREE; (3) the TECH TREE as the central development map, a dependency
> graph and not a wish list; (4) the "Lukomorye" interface metaphor, folded in here as
> the pilot chain of branch H.
>
> **What it is not.** It is not a second technology tree.
> [`TECHNOLOGY-TREE.md`](TECHNOLOGY-TREE.md) stays the permanent entry point and the
> current map. This dated file is the release plan, the basis of its decisions, the
> measurements and a snapshot; it stays that until a checked, generated view of the tree
> exists (section II.3). Section II.2 records which parts of the map are out of date. The
> live per-node status view is the user skill `t27-tech-tree` (snapshot 2026-11-02).
>
> **Reading rules.**
> - Every number names its source: a report, a CI run id or a commit.
> - A comparison with another compiler is a **TARGET** until comparable runs exist (same
>   machine, same input, same command).
> - There is no single readiness percent for the project.
> - A typecheck is not a test, and `pass_vacuous` / `pass_ct` rows are not executed
>   runtime tests.
> - A refusal by the reference pipeline is classified separately. Until its cause is
>   located, it counts neither as a proven t27b defect nor as a proven reference defect.

---

## Part I. The t27b release

### I.1 What "100%" means

Two gates, both required, neither implied by the other.

**Gate R1 -- parity.** On one master commit, t27b passes every spec that the reference
pipeline passes. The reference is t27c gen + zig Debug, run by `t27b corpus --reference t27c`.

- **Denominator.** It is recomputed on every run, never frozen. At master `8ca1b0817e`
  (CI run 41321319880, 2026-11-01T15:27Z) it is **2643**. That number equals the ledger's
  2602 rows plus 41 unlisted rows, but equal counts do not establish equal sets: no
  file-by-file comparison has been made.
- **"100%" is a set statement.** It needs a per-file set with unique IDs (spec paths) on
  both sides, compared as sets. Until the two sides are reconciled this way, no single
  percent is quoted for R1.
- **Correctness.** 0 JIT/interpreter mismatches, 0 reference disagreements, and 0 known
  reproducible fuzz disagreements (#12875).
- **Not counted as executed.**
  - `pass_vacuous` (0 tests ran, 4 rows) and `pass_ct` (only compile-time tests ran,
    #12751, 5 rows) are listed beside the tally.
  - Specs the reference refuses (**39** REFBLOCKED in that run) are classified
    separately. They may be left out of the parity measurement, but they are always
    shown next to its result, and each one gets a located cause before it is called a
    reference defect or a t27b defect.
- **Requirement R1-L: the ratchet is green** (no UNLISTED, STALE, OVER CAP or MOVED row).
  Snapshot of the run above: UNLISTED 41, so the requirement is **not met**.
- **Manifest of every release run.** Each run that is quoted for R1 carries: the master
  commit; the spec paths; the reference classification of each path; the t27b result of
  each path; `pass_ct` and `pass_vacuous` counted separately; and every exception with its
  reason. Two runs are compared on the intersection of their path sets only.

**Gate R2 -- production.** This is the definition of done of epic #12877, unchanged:

- `t27b build` emits a runnable aarch64-linux binary;
- instructions executed within 2.0x of gcc -O2 and 2.5x of zig ReleaseFast on the axis-C
  spec set (#8855 protocol, on the lab);
- code size within 1.4x of the optimising builds;
- the t27core test loop within 1.5x of zig Debug;
- 0 known reproducible differential mismatches;
- no coverage exceptions.

One edit to the epic is proposed and is its owner's to make: the epic's success criteria
still say "1,311 files". That is the denominator of 2026-10-10 (files with at least one
test, master `9a0f4c394`). R1 replaces it with the per-run denominator above.

**Non-goals** (from #12877, kept): catching up with LLVM overall; an x86-64 target; making
`t27b test` the default runner before the middle-end lands.

### I.2 Baseline: three measurements, three denominators

| Date | Source | t27b / reference | Share | What is counted |
|---|---|---|---|---|
| 2026-10-10 | [`t27b-bench-2026-10.md`](../reports/t27b-bench-2026-10.md), master `9a0f4c394` (#8817, PR #8855) | 1,296 / 1,311 | 98.9% | files the reference passes with at least one test |
| 2026-10-28 | #12867 (Pareto table), master `5e47682db` | 2454 / 2602 | 94.3% | ledger rows |
| 2026-11-01 | CI run 41321319880, master `8ca1b0817e` | 2497 / 2643 | 94.5% | CI tally: the 2602 ledger rows plus 41 unlisted |

The corpus doubled between October 10 and November 1 (1,311 to 2,643 reference-passing
files). The three rows count different file sets, so the shares are not directly
comparable, and this plan does not claim that the fall is due to corpus growth alone.
What the 2026-11-01 ratchet does establish is narrower: it reports UNLISTED 41 and **0 on
every other counter**, so no row that was already listed got worse.

**Ledger on master** (`docs/reports/t27b_expectations.json`, 2602 rows):

| Verdict | Rows | Note |
|---|---|---|
| `pass` | 2458 | |
| `blocked` | 133 | |
| `pass_ct` | 5 | |
| `pass_vacuous` | 4 | |
| `mismatch` | 1 | `specs/compiler/codegen_conformance.t27`; no dedicated issue (the only reference, #12855, was a re-bless and is CLOSED) |
| `codegen` | 1 | `specs/t27mcp/tool_schema.t27` |

- The cap: `blocked` + `codegen` = 134, against `max_not_pass` 140. That leaves 6 slots.
- The gap: 2643 - 2497 = 146. The listed non-pass rows explain 135 of them (133 + 1 + 1).
  The other 11 sit among the 41 unlisted rows or in the `pass_ct` / `pass_vacuous` kinds;
  the steward's next run says which.
- The risk: if more than 6 of the 41 unlisted rows are blocked, the steward reports
  OVER CAP. Raising `max_not_pass` is never automatic: it is a separate change that
  records the new debt and explains each row behind it.

### I.3 Where t27b stands against zig, gcc, clang and rustc

**BASELINE 2026-10-10.** Every figure in this section comes from the 2026-10-10 report,
master `9a0f4c394`, on the t27c lab (x86_64, AArch64 under qemu), #8855 protocol. None of
them is "today": each is re-measured with the same protocol before it is quoted as current.

**Compile time** (18 specs, geomean of the per-spec warm medians). The pipelines do not do
the same work, so each row says what its time includes:

| Pipeline | What the time includes | ms | Ratio to t27b test-compile |
|---|---|---|---|
| t27b test-compile | native x86_64 process: front end and AArch64 code generation, tests included; stops before mapping the JIT; no object written, no link | 4.75 | 1.00 |
| gen-c + gcc -O0 | t27c gen-c, then gcc to an object; no link | 42.0 | 8.84x |
| gen-c + gcc -O2 | the same at -O2 | 100 | 21.0x |
| gen-c + clang -O2 | gen-c, then clang to an object; no link | 105 | 22.1x |
| gen + zig Debug | t27c gen, then a linked zig test binary: test runner, std panic and formatting, LLVM, LLD | 3050 | 642x |
| gen + zig ReleaseFast | the same with optimisation | 13808 | 2906x |
| gen-rust + rustc -O0 / -O3 (14 specs) | gen-rust, then rustc to an object without tests; compared with `t27b build` to a Mach-O object without tests (4.7 ms) | 56 / 69 | 12x / 15x |

These ratios compare pipelines with different outputs: t27b produces no linked binary,
while the zig rows include building and linking one. They are not a general claim that
t27b compiles "2906x faster than Zig". Most of zig's time per spec is fixed cost; in the
batched run below, that part is shared across 20 specs.

**Batched, 20 specs in one zig invocation:** the zig ratio falls to 8.6x (Debug) and 46x
(ReleaseFast). t27b has no multi-file mode yet, so its figure is the sum of 20 processes.

**Throughput:** t27b test-compile handles 183 files/s (567 files in 3.10 s). Against that,
gen-c + gcc -O0 is 6.4x slower and gen-c + gcc -O2 11.5x slower.

**Generated-code quality** (20 axis-C specs; the ratio is t27b over the other pipeline,
so above 1 means t27b does more):

| Pipeline | Instructions executed | Emulated run time | Code size |
|---|---|---|---|
| zig Debug | 0.543 | 0.687 | 0.655 |
| gcc -O0 | 0.908 | 1.11 | 1.34 |
| gcc -O2 | 3.43 | 4.05 | 1.82 |
| clang -O2 (9 specs) | 3.50 | 3.72 | 1.69 |
| zig ReleaseSafe | 3.17 | 3.41 | 1.89 |
| zig ReleaseFast | 4.47 | 4.14 | 2.03 |
| rustc | not measured: its objects carry no tests | | |

- **Crypto (tier 2, 4 specs, against zig only):** 10.1x zig ReleaseFast in instructions and
  5.3x in run time.
- **Overflow checks:** they cost about 1.12x in instructions and 24% in emulated time.

**Resources and correctness:**

| Axis | t27b | Others |
|---|---|---|
| Max RSS, median | 5.3 MiB (48 MiB worst) | zig 354 MiB (Debug) / 500 MiB (ReleaseFast); gcc 27-32 MiB; clang 68-76 MiB; rustc 112-120 MiB |
| Footprint | one 3.1 MB binary, no assembler or linker | zig 363 MB; gcc for aarch64 about 145 MB; rustc 790 MB |
| Agreement with the reference | 0 of 8,344 tests differ, on that report's test set at `9a0f4c394` only | zig ReleaseFast differs from zig Debug on 7 files; the C pipelines differ from themselves across -O levels on up to 39 files |
| Builds | deterministic | -- |
| Random-program fuzz against the reference | 7 disagreements per 1,000 programs (seed 1791653965, commit `8e2e44b7e`) | -- |
| Test loop, t27core | 8.3x slower than zig Debug: every test copies the module state | -- |
| Share of t27b that is generated from `.t27` | 36% of the backend; 12% counting the t27c front end it mounts | -- |
| Artifact | a Mach-O object only: no ELF, no link | every other pipeline produces a static aarch64-linux executable |

**Verdict, BASELINE 2026-10-10, scoped.** t27b is a fast baseline compiler. Its compile
time is about 5 ms per spec, front end and code generation with tests and without a link.
It is a 3 MB binary using 5 MiB of memory, with no LLVM. It agrees with the reference on
0 of 8,344 tests in that report's set at `9a0f4c394`; next to that stand the 7 fuzz
disagreements per 1,000 random programs. Compile time is the axis to lead with. Its code
is at gcc -O0 level, 3 to 5 times behind every optimising pipeline. On Linux it is a JIT
test runner, not yet a compiler that ships binaries. Binary size and RSS describe
footprint; they are not evidence of a sandbox or of isolation.

### I.4 The comparison matrix for the release

The owner's requirement: every speedup is compared against zig, gcc, clang and rustc. This
matrix is the table each landed slice updates (FR-004 of #12877). The baseline column is
BASELINE 2026-10-10, not today. Every cell in the target column is a TARGET, and each
target is measured by the #8855 protocol on the lab, with the pipeline contents of I.3.

| Axis | BASELINE 2026-10-10 | Target | Source |
|---|---|---|---|
| Compile time vs gcc -O0 / gcc -O2 / clang -O2 / zig Debug / zig ReleaseFast / rustc -O0 (pipelines differ, see I.3) | 8.84x / 21.0x / 22.1x / 642x / 2906x / 12x | after the middle-end lands, still faster than gcc -O0 per spec | proposed here; #12877 sets no compile-time guard |
| Batched compile vs zig Debug / zig ReleaseFast | 8.6x / 46x faster (20 specs) | under 25 ms per spec in a 20-spec batch | #12873 |
| Instructions vs gcc -O2 / zig ReleaseFast | 3.43x / 4.47x | at most 2.0x / 2.5x | #12871, #12877 |
| Instructions vs clang -O2 / rustc | 3.50x (9 specs) / not measured | record both with the same protocol | proposed here |
| Emulated run time vs gcc -O2 / zig ReleaseFast | 4.05x / 4.14x | record it beside the instructions; no separate target | proposed here |
| Code size vs gcc -O2 / zig ReleaseFast | 1.82x / 2.03x | at most 1.4x | #12877 |
| t27core test loop vs zig Debug | 8.3x slower | at most 1.5x | #12874 |
| Matmul vs clang -O2 | 6.1x behind | follows the middle-end | #6572 |
| Agreement with the reference | 0 of 8,344 (that set, `9a0f4c394`) | 0 on the per-run corpus, with the run manifest of I.1 | R1 |
| Fuzz | 7 per 1,000 | 0 reproducible | #12875 |
| RSS / footprint | 5.3 MiB / 3.1 MB | must not grow past gcc's 27 MiB / 145 MB | proposed here |
| Runnable aarch64-linux binary | 0 | 1 binary; 2 data-section specs pass; readelf clean | #12872, #11998 |

### I.5 Release tracks

Each track gives its baseline, its target, its issues and its first link. The gate every
slice passes is taken from #12877:

- no value, exit-code, trap, overflow or layout disagreement on the corpus it touches;
- axis-C re-measured with the #8855 protocol;
- a fuzzer receipt (#12875);
- native ratchet green;
- the ledger row written.

Heavy runs go to the lab, never to the Mac.

| ID | Track | Baseline -> target | Issues | First link |
|---|---|---|---|---|
| T1 | Ledger hygiene | UNLISTED 41 -> 0; one mismatch row with no issue | #12868, #8186, #8321, #9023, #10858; corpus ratchet red #12959 | the steward writes the 41 rows from master's next run; file one issue for `codegen_conformance.t27` |
| T2 | Reference refusals | 39 REFBLOCKED -> each one classified by a located cause | reference fails where t27b passes: #11755 | sort the 39 by first error (for example `specs/tri/crypto/hmac.t27`: undeclared identifier `SHA256`); locate each cause, then file it where it lies (the reference, t27b or the spec) |
| T3 | Coverage | 2497 / 2643 -> 2643 / 2643 | #12876, #12867, #9065 (28 ml specs, cross-module names), #10630, #9879, #11542, #11545, #11622, #8959; epic #6063, #5977, #6464-#6468, #6477, #8064 (test blocks for specs whose functions are never called) | the #12867 cheapest-first order below |
| T4 | Wrong values | 1 JIT/interp mismatch -> 0 | #7268 (`?T` JIT vs interpreter), #7445 (NaN in intFromFloat), #8074 (assert counters), #8079 (comptime local const coercion) | name the spec behind the run's 1 mismatch (the CI notice gives only the count; the ledger's one `mismatch` row is `codegen_conformance.t27`), then match it to an issue, #7268 being the first candidate |
| T5 | Fuzz gate | 7 per 1,000 -> 0 reproducible, permanent gate | #12875 | make the fuzzer receipt a landing input |
| T6 | Middle-end | 3.43x gcc -O2, 4.47x zig ReleaseFast -> 2.0x / 2.5x | #12871, #6572 | one pass per slice; each slice posts its axis-C delta |
| T7 | Code size | 1.82x / 2.03x -> 1.4x | #12877 | follows T6 (dead-code removal and the peephole pass) |
| T8 | ELF and linking | Mach-O only -> one runnable aarch64-linux binary | #12872, #11998 | ELF64 object for one tier-1 spec, then the writable data section |
| T9 | Batch build | 20 processes -> under 25 ms per spec batched | #12873 | one process, many specs |
| T10 | JIT test isolation | 8.3x zig Debug -> 1.5x | #12874 | reset only mutable state between tests |
| T11 | Frames and wide integers | per-function local-array limit; u128 and wider parked | #6573, #9880 (frames over 16 KiB, stack probing), #7245 (parked) | #9880 |
| T12 | Host ABI and effects | no host calls | #8944, #8946, #10902 (`@extern` to libSystem), #8972 (AAPCS64) | links to branch A7 |
| T13 | Self-hosting, generated share | 36% backend / 12% with front end | #6198 (t27b fully generated), #8951 (t27b builds itself), #8949, #8950, #8590-#8592, #9067 | not a release gate; tracked for R3 |
| T14 | Independent trust | DDC verdict `DDC_BACKEND_AGREEMENT`, not `DDC_INDEPENDENT` | #8606 (multi-signer), #8323 (a64 against the ARM ISA spec) | not a release gate; R3 |
| T15 | t27o and JIT research | -- | #10879, #10900, #10901; #8324 (copy-and-patch) | research, outside the release |
| T16 | Lab and publication | labs on Railway; blog gap | #11040 (one lab service in `.t27`), #12865, #12866, #12869; tri has no blog subcommand yet (#12630) | the progress card `specs/blog/t27b_progress.t27` (last changed 2026-10-05) redrawn per the epic-progress rule |

**Coverage order (T3), from #12867.** These are the first refusals by count on 2026-10-28:

| Construct | Specs |
|---|---|
| `ExprIdentifier` (undeclared) | 14 |
| `ConstDecl` | 14 (+3 with a slice) |
| `@sin` | 11 |
| `FnDecl` with a `ref var` parameter | 10 |
| `ExprArrayLiteral` | 9 |
| `[N]T` | 8 |
| `StructDecl` | 8 |
| `ExprReturn` of a frame address | 7 |

The cheapest-first order:

1. re-judge the bucket whose rows may be reference bugs;
2. the scope rule;
3. `ConstDecl` evaluated at compile time;
4. the slice lane;
5. libm `@sin`.

Every fix starts as a `.t27` plan module, reaches Rust through t27c's gen-rust and is
mounted by `#[path]`. Hand-written lines under `cli/t27b` stay net <= 0 (#8236).

### I.6 Milestones and order

**R1 Parity.**

- **Order:** T1, then T4 and T5 in parallel, then T2 and T3.
- **Why T1 first:** while master's ratchet is red, every PR is unstable. And the gap of
  146 cannot be explained until the 41 rows are judged.
- **Why T4 and T5 next:** a wrong value is worse than a refusal. Known wrong results
  (the `mismatch` row, the fuzz disagreements) are under change control from day one:
  each has an issue, and no slice lands that adds one.
- **Then T2 and T3:** classifying the reference refusals and widening coverage both
  change the denominator, so they follow the correctness work.
- **The cap:** raising `max_not_pass` is a separate, explained debt change, never a side
  effect of a coverage or ledger PR.

**R2 Production.**

- **Order:** T8 and T10 first (narrow and independent of each other), then T9, then T6
  slice by slice behind the T5 gate, with T7 following T6.
- **Why T8 early:** it is what turns t27b from a test runner into a compiler that ships
  binaries, and it does not wait for the middle-end.

**R3 Trust and self-hosting.**

- T13, T14 and T15. Not a release gate.
- The TECH TREE carries them as CANDIDATE nodes (A5, A6).

---

## Part II. The TECH TREE

### II.1 Thesis, and what a node is

**Thesis** (the owner's, translated): *T27 is a language of verifiable contracts and
executable components that link intent, constraints, implementation, proofs and result.*

**The tree is a dependency graph.** Every node follows one flow:

    need -> capability -> dependencies and constraints -> task for people and agents
         -> verified result -> next unlocked capability -> use of TRI

A capability that working code has not proven is a **CANDIDATE**, not a property of the
language. CANDIDATE is a label on a claim; it does not replace the node's states (II.4). A
green test of a pure function does not open an "autonomous product is ready" node. A
passing distribution test does not open real payouts.

**A node exists before it lands.** Local work is a node too; where it stands is recorded,
not hidden until merge.

### II.2 Inventory of the maps that already exist

This is step 1 of the owner's first order.

| Map | Home | What it covers | Status scale | Last change | Verdict |
|---|---|---|---|---|---|
| Technology tree, Ring 31 | [`TECHNOLOGY-TREE.md`](TECHNOLOGY-TREE.md) | ring roadmap to the agent swarm, 308 lines | `[v] [~] [ ] [?] [!]` | dated 2026-04-04; last commit 19cc65a5b9 (2026-10-12) | **The permanent entry point and the current map; kept.** Parts are out of date: some text is transliterated Russian, against LANG-EN, and its metrics table marks "Compiler self-hosting / Fixed point" as `[v] Done` with no receipt (#8951, t27b builds itself, is OPEN; the DDC verdict is backend agreement, not independence). Those rows get corrected in place. Its sections and links stay; nothing moves out of it until its consumers are checked, and this dated file is never a second tree beside it. |
| T27 TECH TREE | user skill `t27-tech-tree`, daily refresh routine | 9 engineering branches, four critical chains | specified -> tested -> integrated -> measured -> accepted; CONFIRMED / PARTIAL / BLOCKED / NEXT | snapshot 2026-11-02 | The live status view; kept. It has no security branch (F below). |
| Science stack | user skill `tech-tree-roadmap` | 8 layers: math anchor, formats, silicon, manuscripts, monetisation | its own | -- | A separate tree; not merged into this one. |
| Capability cards | `specs/trinity/capabilities/*.t27` (52 cards) | one card per capability | `EVIDENCE` measured / declared / specified / external / not-claimed; `DISPOSITION` executable / declared / adapter / external / deprecated / out-of-scope / research / catalog-only | -- | **The node schema.** The candidate canonical home (II.3). |
| T27F surfaces | `specs/t27f/frontend.t27` | 15 UI surfaces | `ST_LIVE` 0, `ST_LAB` 1, `ST_PARTIAL` 2, `ST_BLOCKED` 3, `ST_SPEC` 4 | -- | Branch H's status source. |
| Queen priority | `specs/queen/priority.t27` | which issue the Queen picks | labels P0 / P1 / none | -- | The current picker; connected to the tree last (step 6). |
| Tech-tree skill spec | `specs/skills/trinity-tech-tree.t27` | -- | -- | -- | `SPECS : [0]str = []`, an empty shell. Fill it from the cards or remove it; never start a second one. |
| t27b progress card | `specs/blog/t27b_progress.t27` | Part I's public card | percent with its formula | 2026-10-05 | Stale; redraw it after each milestone. |
| Roadmap | `docs/ROADMAP.md` | old roadmap | -- | 2026-07-05 | Stale; point it here or at the tree's home. |
| t27b ledger | `docs/reports/t27b_expectations.json` | one row per spec | t27b verdict kinds | every steward run | Branch A's receipts. |
| Work inventory | PR #12982 (OPEN), Phase A of 2026-10-31 | sessions, PRs, worktrees and branches | -- | -- | Complementary: work in flight, not capabilities. |
| Next-step decider | `next_step.t27` | event -> decision | -- | -- | Not on master (local commits only). Not a node until it lands. |

### II.3 Node fields: reuse the capability-card schema

The owner's node fields are mapped onto the fields a card already carries. Missing fields
are added by **one** schema extension, later, not now.

| Owner's field | Card field today | Gap |
|---|---|---|
| ID, name | `ID`, `TITLE` | -- |
| Need, beneficiary | `NOTE` (free text) | `NEED`, `BENEFICIARY` |
| Dependencies | -- | `DEPENDS_ON` (card IDs) |
| Owner | `OWNER_REPO` (a repository) | `LANE_OWNER` |
| Status | `EVIDENCE`, `DISPOSITION` | `STATUS` on the ladder of II.4 |
| Acceptance | `ACCEPTANCE` | -- |
| Code and evidence | `CANONICAL_SPEC`, `IMPLEMENTATION`, `GENERATED`, `TARGETS`, `EVIDENCE_SOURCE` | -- |
| Cost | -- | `COST` |
| Risks, permissions | -- | `PERMISSIONS` |
| Next unlocked | -- | `UNLOCKS` |
| Stop conditions | -- | `STOP_IF` |

When the extension lands, the markdown view, the skill table and a T27F graph are all
generated from the cards. None of them stays hand-written.

### II.4 Status ladder, and the receipt that moves a node

The owner's ladder: **IDEA -> RESEARCH -> SPECIFIED -> IMPLEMENTED -> TESTED ->
RUNTIME_VERIFIED -> ADOPTED**, plus **BLOCKED**, **REJECTED** and **DEPRECATED**. A node
moves only on a receipt (a merged commit, a CI run id, a command and its output), never on
a message saying that it moved.

| Ladder | Existing equivalents | The receipt that moves a node here |
|---|---|---|
| IDEA, RESEARCH | card `DISPOSITION` research; `[?]` | an issue in the four-section shape |
| SPECIFIED | skill "specified"; `EVIDENCE` specified; `ST_SPEC`; `[ ]` | a merged `.t27` that typechecks. A typecheck is not a test: `assert 1 > 2` still typechecks. |
| IMPLEMENTED | `[~]` | code, or generated code, exists and builds |
| TESTED | skill "tested" | executed per-test counts above 0, with `pass_vacuous` and `pass_ct` reported apart. TESTED always carries its scope: what ran, at which revision, with which result. A ledger `pass` is not product readiness. |
| RUNTIME_VERIFIED | skill "integrated" / "measured"; `EVIDENCE` measured; `ST_LIVE`, `ST_LAB`; `[v]` | a CI run id or a receipt from the real runtime, not from a simulated handler |
| ADOPTED | skill "accepted" | the decision and who made it. A second consumer is evidence of reuse, not the definition. |
| BLOCKED | `ST_BLOCKED`; `[!]`; skill BLOCKED | the named blocker and its issue |
| REJECTED, DEPRECATED | `DISPOSITION` deprecated / out-of-scope | the decision and who made it |

**Four dimensions, recorded apart.** The ladder is one of them; a node is never collapsed
into one word.

| Dimension | Values | Example |
|---|---|---|
| Maturity | the ladder above (IDEA .. ADOPTED) | IMPLEMENTED, TESTED |
| Integration | LOCAL, PR, MERGED | a local commit is LOCAL, not absent |
| Evidence | commit, test report, runtime trace | `t27b test` rc and counts at a named revision |
| Scope | pure function, bounded run, production | a pure-function test says nothing about production |

So "TESTED, LOCAL, test report at `abc123`, pure function" is a complete status; "done" is
not.

**Two trust rules from the owner, enforced by the ledger kinds:**

- A reference error never becomes a false compiler defect; REFBLOCKED rows stay outside
  t27b's denominator.
- A passing check is never presented as executed tests; `pass_ct` and `pass_vacuous`
  stay apart.

### II.5 The branches

Branches A, B, H and C are drawn node by node (step 4 of the owner's order). D, E, F and
G are linked at issue level for now. Each node has two status columns:

- **Contract:** what the `.t27` and its tests prove.
- **Runtime:** what a real run has shown.

#### A. Language and tools -- trustworthiness first

| Node | Contract | Runtime | Evidence | Next |
|---|---|---|---|---|
| A1 Reference defects kept apart from compiler defects | TESTED | RUNTIME_VERIFIED | CI run 41321319880: "reference disagree 0", 39 REFBLOCKED classified | T2 |
| A2 Executed tests kept apart from checks | TESTED | RUNTIME_VERIFIED | the ledger kinds `pass_vacuous` / `pass_ct` (#12751) | #8064 (test blocks for specs whose functions are never called) |
| A3 Coverage parity (R1) | TESTED | 2497 / 2643 on run 41321319880 | ledger, ratchet | T1, T3 |
| A4 Production codegen (R2) | SPECIFIED (issues only) | -- | #12877 | T8, T10 |
| A5 Self-hosting | CANDIDATE | -- | #8951 OPEN; the old tree's "[v] Done" has no receipt | R3 |
| A6 Independent trust | RESEARCH | DDC backend agreement only | #8606, #8323 | R3 |
| A7 Effects through capability handles | TESTED with simulated handlers: `specs/effects/capability.t27` (6 tests), `clock_cap.t27` (9), `fs_cap.t27` (10), `sim_rand.t27` (2), `replay_oracle.t27` (6); all ledger rows `pass` | no real host handler verified | #9001, #9002, #9004, #9005, #9008, #9011, #9012 | one host handler (clock first) with a recorded run |
| A8 Host ABI | SPECIFIED | -- | #8944, #8946, #10902, #8972 | T12 |

**Strength used:** about 5 ms from spec to tested code, and agreement checked on every run.

**Stop if:** a slice moves a listed ledger row backwards, or raises `max_not_pass` by more
than its new rows.

#### B. Agents and T27 OS -- the autonomous loop

The owner's chain: identity -> attempts and events -> permissions and budgets -> planning
-> execution -> verification -> recovery -> autonomous continuation.

| Node | Contract | Runtime | Evidence | Next |
|---|---|---|---|---|
| B1 Identity: actors and the kernel | TESTED: `specs/queen/actors.t27`, `specs/t27os/kernel.t27` ledger `pass` | the live Queen runs outside these specs (trios agent server) | #7851, #9021, #12884 | kernel actors take one real dispatch |
| B2 Attempts and events | TESTED: the unified task view `specs/queen/tasks.t27` (ledger `pass`; #7718, #12974). SPECIFIED at best: chat and delegation events (#13072, #13073) | not one real event shown end to end | the unified inbox #12973 is OPEN | one real DSH event -> the event contract -> the inbox |
| B3 Permissions and budgets | TESTED: `specs/claw/model_route.t27` ledger `pass` | routing not measured on accepted work | Matryoshka #12945, #12951, #12962 (baseline blocked by host load) | a baseline with explicit gaps |
| B4 Planning | SPECIFIED: `specs/queen/priority.t27`; roadmap from one source #9022 | label picking only | #13080 (Pareto plan) | step 6 of the owner's order |
| B5 Execution | IMPLEMENTED in parts: lanes as panes (#11316); coders in T27 OS (#13018, #13019, #13020) | the T27 OS app launch receipt is missing (#13074) | #11315, #12479 (releases) | #13074 |
| B6 Verification | per-task gates exist (tests, seals, ratchets) | -- | TRI CLAW queue #10393 | -- |
| B7 Recovery | SPECIFIED: the Doctor replay test #13049 | -- | -- | #13049 |
| B8 Autonomous continuation | CANDIDATE | supervisor disabled; `next_step.t27` not on master | #13039 (serve loop) | not before B2 to B7 have runtime receipts |

**Strength used:** a 3 MB compiler with 5 MiB of memory lets an agent re-check its own
change in milliseconds, inside a pane, on a free tier.

**Stop if:** a node claims RUNTIME_VERIFIED from a hand-written success event or from an
LLM message.

#### H. Interfaces and products -- users need not learn T27

| Surface (`specs/t27f/frontend.t27`) | Status |
|---|---|
| graph, outline, map_still, graph_page, dashboard | LIVE |
| hot | PARTIAL |
| check | BLOCKED |
| particle_reel, still | LAB |
| preview, map_video, particle_live, ui_plan, petal_menu, widget_factory | SPEC |

The `research_graph` row exists only in open PR #13053.

Related epics: #10266 (T27F Live), #10782 (27-petal menu), #10915 (gen-UI content
factory), #10937 (widget factory), #11038 (the map of every T27F track), #12988 (live
actors map), #13044 / #13045 / #13056 (the physics model and the heat-bench graph).

The pilot chain of this branch is Lukomorye, section II.9.

#### C. TRINET economy -- payment follows proof, never replaces it

The owner's chain: verified service -> payment obligation -> 1:1:1 split -> ledger ->
refunds and disputes -> external payments.

| Node | Contract | Runtime | Evidence |
|---|---|---|---|
| C1 Verified service | SPECIFIED | -- | a Queen job card that pays verified work #8612; network MVP epic #8613 |
| C2 Payment obligation | TESTED: `specs/network/mvp.t27`, `mvp_v2.t27`, `mvp_v3.t27` ledger `pass` | none | -- |
| C3 Three-way split | **Target economics, the owner's decision of 2026-11-02:** 3 TRI -> 1 TRI to the provider; 1 TRI to the fund for creators, operations and reserves; 1 TRI to the direct referrer. Whether the existing contracts match this decision is still being checked: `specs/verified/payout.t27` (`split_fits`, `trade_split_fits`, `TRADE_SHARES` = 3) and `specs/automation/token-wallet.t27` were written against the decision of 2026-10-23, so their old ledger `pass` does not make C3 TESTED. The wallet is not changed by this plan. | none | #10886, #10904 (TRI CLAW claims); reconciliation draft PR #13085 |
| C4 Ledger | TESTED: `specs/trinet/ledger.t27` ledger `pass` | none | -- |
| C5 Refunds | TESTED in part: the `refunded` field in `mvp_v3.t27`; the escrow refund of `specs/network/pool.t27` (ledger `pass`) | none | -- |
| C6 Disputes | TESTED in part: `specs/network/usage.t27` holds a DISPUTED author's share, unpaid, until that author's own signature confirms the row (ledger `pass`; #8789). Accounting only. No resolution process (who decides, appeal, deadline) found. | none | -- |
| C7 External payments | not opened | -- | needs F, the founder's mint authority (`specs/trinet/mint_authority.t27`), and the legal and compliance plan in FINANCE_AND_COMPLIANCE.md (golden-chain-international) |

Related: #11525 (free provider capacity and verified rewards), #12490 (development through
actors with a TRI-credit payout design).

**Rules:**

- No value claim for XP, and no promise of $TRI.
- Ads and referrals may fund development; they never buy a bypass of acceptance.
- TRI funds movement along the graph; a payment never stands in for a receipt.

#### D. The graph of people, agents and knowledge

There are three graphs, and each keeps its own spec:

- **The social graph.** No spec found yet: IDEA.
- **The referral tree.** Only the referral share of C3 exists.
- **The ledger.** C4.

An edge in one graph never implies an edge in another: a referral grants no permission,
and a follow moves no money.

The only file in `specs/graph/` is `knowledge_graph.t27`. It has **no t27b ledger row**,
so whether t27b runs it is unknown; it stays SPECIFIED at best. See also #11632 (spec
storage and a Graph RAG mesh).

#### E. Hardware and Analog -- with the right to a negative result

The owner's chain: semantics -> device model -> block -> system -> FPGA -> measurements ->
external reference.

**State, as in the skill snapshot of 2026-11-02:**

- AX7203 smoke fix: merged (#12965).
- Placement budget: a draft PR (#12969) with failing checks.
- No `.bit` has ever been produced.
- Loading the board needs the owner's separate permission.
- Analog: SPICE read and linear circuits are CONFIRMED; nonlinear blocks are PARTIAL
  (#12989, #10777).
- The analog checklist is at 29 of 39 rows. These are rows, not readiness.

**Related issues:**

| Topic | Issues |
|---|---|
| Measured weak points of gen-verilog | #5905, #11183, #11217, #2410, #2869 |
| TRI-NET over UDP | #8327 |
| xc7 primitives | #9031 |
| WebAssembly on the AX7203 | #9367 |
| t27 against direct Verilog | #10066 |
| DOOM on the AX7203 | #12387 |

Verilog-A and a mixed-signal chip stay RESEARCH. A negative result is a valid outcome and
is recorded as one.

#### F. Security and governance -- cross-cutting, never "after the economy"

F gates every C node before external payments, and every H node before anything is
published or shared. Existing gates:

- secret scanning on pre-commit and in CI (gitleaks, #6433 canonical);
- the own-language gate (`specs/policy/own_language.t27`) and the net-zero foreign budget
  (#7371, #8236);
- the issue-shape gate (#7498);
- the founder-only mint authority;
- the rule that a session merges only its own PRs.

Open: #8606 (multi-signer receipts), #10457 (seal write safety), #10727 (seal dependency
hashes), #8041 (the `.t27` crypto against Wycheproof). The children's-mode limits of
II.9 are F nodes too.

#### G. Data, research and reproducibility

What exists:

- the #8855 benchmark protocol and its "how to reproduce" section;
- signed per-commit corpus receipts (#7576) and the DDC receipt (#7706);
- the claims register (`RESEARCH_CLAIMS.md`), with the withdrawn-number gate that keeps a
  retracted figure out of live documents.

Open: #8675 (disaster recovery off Railway and GitHub) and #8041 (test vectors).

### II.6 Where t27b's strengths pay

| Strength (measured 2026-10-10) | Pays in |
|---|---|
| About 5 ms from spec to tested code; 183 files/s | H: the Cat answers "this check passed" while the user is still looking. B: an agent re-checks every edit. A: the whole corpus on every master commit. |
| 5.3 MiB RSS, one 3.1 MB binary, no LLVM | B: panes on small machines and free tiers. H: the sandbox ships inside T27 OS. G: cheap re-runs. |
| 0 of 8,344 disagreements; every test run twice (JIT and interpreter) | A: trust. C: a verified-service receipt can cite an executed run. F: a receipt worth signing. |
| Deterministic builds | G: reproducible receipts. F: multi-signer receipts (#8606). |
| Weaknesses: -O0-level code, Mach-O only, the JIT on arm64 only | not yet for compute-heavy products; R2 first. An x86-64 target is a non-goal of #12877. |

### II.7 Language-evolution gate: six checks

A new language feature is considered only for a **confirmed product limit**: a node that
is BLOCKED by the language, with the blocking spec named. It then answers six checks, in
this order. The first "yes" among checks 1 and 2 ends the question without a language
change.

| # | Check | Evidence that answers it |
|---|---|---|
| 1 | Could it be a library (a `.t27` module)? | a draft module and the test that shows what it cannot express |
| 2 | Could it be a thin host adapter, through an effect handle? | the `specs/effects/` pattern applied, or why it fails |
| 3 | Does it need new semantics? | the case written against the current semantics |
| 4 | What does it cost each backend (t27c gen-*, t27b, gen-verilog)? | a per-backend plan, and the ledger rows it would move |
| 5 | Are there negative checks? | tests that must fail without the feature, and a negative control |
| 6 | Can it be rolled back? | the removal path, and which specs would break |

**Worked example.** Lukomorye's "night" needs no feature. In the first slice day and night
are an explicit input to a pure function (check 1 answers itself: existing functions and
tests express it). The clock capability (`specs/effects/clock_cap.t27`) comes later.

### II.8 Prioritisation

1. **Exclude first** whatever is not allowed:
   - an F gate;
   - only-t27 (no hand-written non-t27 logic over the budget);
   - owner-only decisions (the `owner-approved-foreign` label, the gate files, minting,
     board loads, legal commitments);
   - the children's-mode limits.
2. **Then rank** what remains by: value; dependencies already unblocked; cost;
   risk; verifiability (is there a receipt we can produce?); reuse; demand.
3. **Money does not change the rank of acceptance.** Ads, referrals and TRI fund movement;
   they never buy a skipped gate.
4. **The Queen's labels stay the dispatch input.** The graph's rank feeds the P0 / P1
   labels of `specs/queen/priority.t27` only after step 5 of II.10 has produced a verified
   result.

### II.9 Branch H pilot: Lukomorye

Lukomorye is the seashore with the oak and the learned cat from Pushkin's prologue to
*Ruslan and Lyudmila*. The owner uses it as the shape of T27 OS for a newcomer.

| Image | Meaning in the system |
|---|---|
| The oak | the TECH TREE |
| Roots | language foundations, security, verified primitives (A, F) |
| Branches | the directions A-H |
| Leaves | small tasks |
| Fruits | working apps and verified results |
| The golden chain | the links intent -> code -> check -> result. TRI settlement is a separate layer, explicitly marked. |
| The learned Cat | the helper: explains the code, runs the checks |
| Fairy companions | agents, each with a role and permissions |
| The glade | a personal sandbox |

**The Cat's labels** are bound to evidence, not to tone:

- "I propose" is a proposal: SPECIFIED, or a CANDIDATE.
- "Check passed" is said only on an actual tool result: TESTED, with a test count above 0
  and not vacuous.
- "Scene running" is said only on observed execution.
- On a refusal the Cat explains the refusal and draws no success.

There is never an invented "the compiler checked it". The Cat never calls a program working
before its check passes.

**First entry.** No terminal. The user sees the oak and the Cat, a greeting, and three
choices:

- animate a character;
- a small game;
- a house that reacts to commands.

The example wish: "when night falls, let the light come on in the window". The screen has
three parts: *My wish | How it works | What came out*. The first success is the user's own
working thing.

**Errors as riddles.** "Undefined identifier: night" becomes a question: add a clock, or a
"Night" button? The original diagnostic stays one click away, in an expandable card.

**Modes.** *Fairy tale*, *Workshop* and *Explorer* are three views of one model. This is
T27F's rule: one spec, one model, many views.

**Unlocking is by mastered actions**, never by screen time or by TRI:

| Mastered action | Opens |
|---|---|
| a colour | parameters |
| a condition | behaviour |
| two cases checked | testing |
| two modules | building together |

**Fruit card.** Every fruit shows its creator, its modules, its checks, what can be
changed, and how to copy it. The graph is an inhabited world, not a leaderboard.

**The first slice** (the owner's choice, 2026-11-02): *the Cat and the house whose window
lights at night*, issue #13089. One path, end to end:

    T27 OS window -> "Night" button -> .t27 logic -> the window lights
                  -> the user changes the light's colour -> undo

- **No real clock.** Day and night are an explicit input to deterministic `.t27`; a clock
  comes later.
- Natural-language wishes and agent code generation come next, not in this slice.
- No ads, wallets, referrals, external publishing or arbitrary shell access.
- Work order: the scene in the existing T27 OS UI; a minimal behaviour model; executable
  checks; a visible result and one user change; undo and restore.

**The wider chain**, for after the slice. "Don't build the universe first": eight nodes,
each on pieces that exist. The status of a surface is the surface's own: a PARTIAL surface
does not make the scene PARTIAL.

| Node | Step | Pieces that exist | Status today | Acceptance |
|---|---|---|---|---|
| H-L1 | The oak screen with one task | `dashboard`, `graph` surfaces (LIVE); `petal_menu`, `ui_plan` (SPEC) | SPEC | the screen opens with one task and no terminal |
| H-L2 | A wish in natural language | `widget_factory` (SPEC); an agent drafts | IDEA | the draft is shown as an idea, never as a result |
| H-L3 | A small `.t27` project | the house model of #13089, day/night as input | IDEA until #13089's spec lands | it typechecks, and its tests are written |
| H-L4 | Run in a restricted environment | `specs/effects/clock_cap.t27`, `fs_cap.t27` (simulated handlers, TESTED); t27b's JIT on arm64; the in-browser runner on t27.ai (still to be inventoried: which runtime, and whether it executes tests) | IDEA. The handlers' tests are TESTED, but simulated effect tests do not prove the isolation of the JIT. | tests execute with a count above 0, in the sandbox |
| H-L5 | A visible result | `hot` (PARTIAL), `preview` (SPEC) | IDEA | the window lights when the user presses "Night" |
| H-L6 | One change by the user | `hot` (PARTIAL) | IDEA | the user changes the light's colour, and the check re-runs |
| H-L7 | One clear error and its fix | `check` (BLOCKED) | BLOCKED | the riddle and the original diagnostic both shown; the fix re-checked |
| H-L8 | Save, and an undo that works | `specs/effects/replay_oracle.t27` (record and replay, TESTED) | IDEA. Replay is TESTED as a contract; replay does not prove a user's undo. | undo restores the last state, observed in the window |

**The chain is accepted when** all eight steps run end to end on a real runtime and are
recorded as a trace. The Cat's "Check passed" appears only after executed tests.

**Children's mode** (F nodes; all hold before any child account exists):

- an isolated sandbox: no shell, no secrets, no personal files;
- nothing is published by default; collaboration only through approval;
- compute limits; undo and restore;
- no ads, no withdrawable TRI, no referral payouts;
- learning rewards are kept apart from money.

The economy layer (C) is absent from this mode.

**The tagline**, translated: *Here ideas come alive. Imagine -- build with the Cat --
check -- give it to the world.*

### II.10 Next steps, in the owner's order

1. **Inventory the existing maps.** Done in II.2.
2. **Link them to files, issues and evidence.** Done for A, B, C and H. D, E, F and G are
   linked at issue level only.
3. **Separate contracts from measured runtime.** The two columns in II.5.
4. **Draw the first four branches.** A, B, H and C in II.5.
5. **Take one real task through a node to a verified result.** Chosen by the owner on
   2026-11-02: **the Cat and the house whose window lights at night**, #13089, the first
   slice of II.9. One track at a time; the other directions wait.

   Part I's T1 (UNLISTED 41) runs alongside as housekeeping. It is the steward's job, not
   the pilot.
6. **Only then connect next-task selection to the dispatcher** (`specs/queen/priority.t27`).

**Later, not now:**

- the one schema extension of the capability cards (II.3);
- generated views of the tree;
- `docs/ROADMAP.md` turned into a pointer;
- the empty `specs/skills/trinity-tech-tree.t27` filled from the cards or removed.

**Decisions this plan leaves with their owners:**

| Decision | Owner |
|---|---|
| The denominator edit to #12877 | that epic's owner |
| Moving any section out of `TECHNOLOGY-TREE.md`, after its consumers are checked | the doc's owner |
| The card schema extension | the capability-card schema's owner |
| The children's-mode policy | the founder |
| Anything in C7 | the founder, with the legal and compliance plan |
