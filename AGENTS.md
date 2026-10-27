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

- **Allowed:** `.t27` specs; files `t27c` generated under a generated root
  (`gen/`, `bootstrap/gen/`, `bootstrap/src/memory/generated/`); prose and data
  (`.md`, `.txt`, `.json`); and **deletions**.
- **Denied:** adding a new hand-written file in any other language --
  `.rs .py .ts .js .sh .zig .c .go .v .lean .yml .toml`, Dockerfile, Makefile and
  the rest of the list in the spec.
- **Allowed without the label since 2026-10-18:** editing a foreign file that
  already exists (`bootstrap/src/compiler.rs`, `cli/t27b`, a workflow `.yml`).
  Owner rule, 2026-10-18 (translated): the label is not for every pull request,
  only for the most important files. The edit is still held by `check_budget()`:
  at most 40 added foreign lines per file and 80 per pull request, and never more
  added than deleted. No label lifts that.
- **The rule is** `specs/policy/own_language.t27`; its `t27c gen-c` output
  `gen/c/policy/own_language.c` runs in `lefthook.yml` (pre-commit, pre-push)
  and in `.github/workflows/own-language.yml` on every pull request. Read the
  spec for the exact list; do not copy it here.
- **The only override** is the label `owner-approved-foreign`, and it is needed
  only for the most important files: a new foreign file, and the gate itself
  (the spec, its generated C, `lefthook.yml`, `.github/workflows/own-language.yml`,
  `tools/policy/foreign-exceptions.txt`). It is applied only on the owner's
  explicit approval, and the pull request body quotes that approval (in English,
  with its date and where it was given).
- **Owner-approved exceptions** live in `tools/policy/foreign-exceptions.txt`:
  data, one path prefix per line, each under a comment naming the approval. On
  an approved branch, add the entry in the same branch; the local hooks read the
  working-tree list, so the commit goes through. CI reads the list from the pull
  request's base, and any change to the list file needs the owner's label, so
  every entry on master was approved by the owner. There is no env-var bypass.
- **Existing foreign code is debt** that only shrinks: by deletion, or by
  replacing it with a spec and its generated output.
- **`--no-verify` is forbidden**, and so is `LEFTHOOK=0`. Install the hooks
  once per clone with `lefthook install`.
- What gen cannot express yet is a compiler defect: file it on the self-host
  epic (#5980) instead of writing the code by hand.

## t27b is written in t27

Owner's rule, 2026-10-05: t27b -- the native backend -- and the tools that
measure it are written in **t27**, not in Rust or Python by hand.

- New t27b logic starts as a `.t27` spec with `test` blocks and reaches Rust
  or Python only through `t27c gen-rust` / `gen-c` / `gen-js`. The generated
  file is never hand-edited (L2).
- What gen cannot express yet is a defect of the self-host work (#5980): file
  it there. Do not work around it in a hand-written file.
- A new hand-written file is denied by the gate in "Only t27" above unless the
  owner labels the pull request `owner-approved-foreign`; an edit to an existing
  one passes within the budget. Either way the PR names the spec that will
  replace it and links the port epic #6198.
- The debt only shrinks, and the gate enforces it: since #8236 `check_budget()` refuses
  any pull request that adds more hand-written foreign lines than it deletes. On
  2026-10-10 (master 1a7c8b939, `wc -l`) it is `cli/t27b/src/**/*.rs` 15627 lines and
  `cli/t27b/tests/*.rs` 8349, against 8004 generated in `gen/rust/tri/t27b`. Measure it
  again with `wc -l` on master; its history is `git log`. A pull request does not append
  its counts here any more: that hand-kept log made every parallel t27b lane conflict on
  this paragraph (#8587).

This is the "Own language first" rule below, applied to code: a project whose
claim is "here is a language worth writing" writes its own backend in it.

**A lane's evidence (#7672).** A t27b coverage PR proves "nothing regressed"
with two signed corpus receipts, not a pasted table of lab numbers.

- Base: `git merge-base origin/master HEAD`. Head: the PR's head, pushed to a
  branch on origin. Take both receipts from the SAME lab: per-file timeouts differ
  between the two machines, so a cross-lab pair shows changes no commit made.
  RETIRED (2026-10-27, owner's word): the Railway labs and the ssh receipts
  corridor are retired as a carrier -- specs/hosting/railway_retired.t27 is the
  law, the corridor is WAITING for its next carrier. The corpus-receipt compare
  command itself stays the standard; the lab side re-arms when a carrier is
  chosen (epic: the Railway retirement sweep).
- From a master checkout's root: `t27c corpus-receipt compare BASE.json HEAD.json
  --challenge <base's> --challenge-head <head's>` (omit a challenge you did not
  write). Paste its output and exit code: `lane` lines name each changed file.
- Exit 3 IMPROVED_ONLY, 0 EQUIVALENT or 4 NEUTRAL may merge. Exit 1 REGRESSED
  blocks the merge; exit 2 REFUSED means the evidence did not authenticate, so
  it proves nothing. The rules are `specs/verified/corpus_receipt.t27`.

## The matryoshka: every layer is generated from t27 and compiles itself (owner rule, 2026-10-11)

The stack is a set of nested layers. Each layer meets three conditions:
1. **Source in t27.** Its logic is written as `.t27` specs with `test` blocks.
2. **Generated by the layer below.** Its code comes out of the previous layer. Hand-written glue only shrinks (#8236).
3. **Proves itself.** It compiles its own `.t27` source and passes its own tests. Building it twice, once with the layer below and once with itself, gives bit-identical output.

The layers today:
- **L0, seed.** `t27c` is hand-written Rust (`bootstrap/src`). It exists only to start the chain, and #5980 P5 retires it.
- **L1, t27core.** The compiler written in t27 (`specs/compiler/core/t27core.t27`), built by `t27c gen-c`. It must write the same bytes `t27c` writes: P0-P3 are done, P4 covers the other backends, P5 replaces the seed.
- **L2, t27b.** The native AArch64 backend. Its decisions live in `specs/tri/t27b/*.t27`, reach Rust through `t27c gen-rust`, and are mounted with `#[path]` (#6198).
- **L3, t27b compiles itself.** t27b runs the tests of the specs it is generated from: `type_text`, `source_text`, `eval_arith`, `i128_plan`, `a64` and `libm` pass under `t27b test --check`.
  - Next, t27b emits the objects for its own generated modules instead of `gen-rust`. Then no Rust stands between a `.t27` spec and the AArch64 that runs t27b.
  - The last step is for t27b to build t27b.
- **L4, hardware.** The Verilog path is decided in `.t27` plans (t27b verilog, t27c silicon), so the die is generated from t27 as well.

How each layer is checked:
- **Fixed point.** Stage N, built by stage N-1, builds stage N+1. Stages 2 and 3 must be bit-identical.
- **DDC.** Diverse double compiling with an independent front end shows the seed hides nothing. See #7706 and #6488 C4.
- **Receipts.** A signed corpus receipt is made for every master commit (#7576). A layer's claim is a receipt, not a table pasted into a PR.

For agents:
- A new layer, tool or service follows the same shape: spec first, generated, self-compiling, with receipts.
- When a layer cannot yet compile its own source, file the gap as an issue under the layer's epic (#5980 for the compiler, #6198 for t27b). Never paper it over with hand-written code.
- A layer is done when its own `.t27` passes under itself and two builds of it are bit-identical (#8920).
- **t27o (Ouroboros)** converts code in other languages into `.t27` (`specs/tools/t27o/rust_convert.t27`, Rust first; the functions behind its Rust std table, each with its I/O proven against Rust, in `rust_std.t27`; run it as `tri t27o <file.rs> [--oracle] [--check]`), so foreign layers are eaten into the matryoshka instead of rewritten by hand.

## DRY: never add what already exists (owner rule, 2026-10-11)

Every spec is a running cost: a seal, a ledger row, CI minutes on every pull request, and tokens for every agent that reads it. So:
- **Search before adding a spec or a function.** Use `t27c dupes --name <fn>` / `--bodies`, `python3 tools/dupe_scan.py --name/--like <spec>` and `specs/tools/catalog.t27`. If a match exists, `use` it or extend it. Never copy it.
- **Extend before creating.** Prefer extending an existing plan or conformance spec over a new file. Keep one conformance spec per area, not one per feature.
- **t27o (the converter) reuses.** It reuses an existing t27 function with the same input/output contract instead of emitting a new body, and reports how many it reused.
- **Duplicates only go down.** `tools/duplicate_bodies_baseline.txt` only moves down. A pull request that adds a duplicate body is wrong even where the check is not required (#8963).

## trigit is the standard: our own git (owner rules, 2026-10-20; standard 2026-10-22)

Owner, 2026-10-22: trigit is the standard, and the swarm uses it to go faster.
trigit is our own git -- the golden chain, the swarm refs and notes, and the
trigit verbs -- while GitHub is a mirror and a window, not the truth (name and
principle, owner 2026-10-20, epic #11385). Every spec, skill, doc and UI calls
it trigit.

- **How work lands now (the accelerating path; use it):** verify locally, land
  on the local golden head `refs/golden/head` by compare-and-swap, reach GitHub
  as one batch PR per 15-minute window. The law is `specs/queen/golden_chain.t27`
  section 6; the operating manual is `.claude/skills/own-git-landing/SKILL.md`;
  the verbs are `tri golden land | push | status`, hosted by
  `specs/tri/land/golden_land.t27`. Read those; this section does not restate them.
- **Why it accelerates:** a plain push restarts every required check at the back
  of an Actions queue of 800-900 runs (#10644, #10588, #6595). trigit judges a
  change by its verdicts locally and talks to GitHub once per batch, not once
  per push.
- **Running today (measured 2026-10-22):** the golden chain and its batch push;
  the verdict cache in `refs/notes/verdicts` (`specs/verified/verdict_notes.t27`);
  heartbeats and claims as refs (`refs/swarm/alive/*`, `refs/swarm/claims/*`,
  written by `specs/t27os/devices.t27`); the T27 OS readers (`statusbar.t27`,
  `queen_dash.t27` `trigit.txt`, `glass_window.t27` flow strip); `tri worktrees`
  for what a checkout holds.
- **The gaps, named so nobody mistakes the standard for the whole:** the
  one-command `trigit claim|hold|release|beat|send|recv|join|board|verdict|status`
  verbs and their TRI CLAW MCP twins (#11385 items 24-26); holds as refs (item 7,
  today disk-based); the mailbox and event refs (items 9-10); the own remote, so
  swarm refs stop riding on GitHub (Layer 0); rerere, co-change prediction,
  speculative lanes, auto-bisect, range-diff review (P2); the `.t27` git core and
  the hardware spikes (P3). Epic #11385 is closed; a gap found under it is filed
  as a Queen-shaped child issue, never papered over with a second coordination
  channel (no new `setInterval`, no second registry).
- **Acceleration is the reason every rule above exists:** trigit was built to
  remove waiting -- 190 tasks blocked by whole-file holds, a personal token
  throttled to about 5 minutes per call, 135 PRs queued for CI (#11385). Do not
  reintroduce a per-push or per-comment coordination path it already replaced.

## Actors, not threads (owner rule, 2026-10-08)

Owner's rule, 2026-10-08: the Queen and the swarm move to the actor model.
Tracking: #7851.

- **Everything that runs at the same time is an actor.** That covers a round,
  a reviewer, a poller and a runner lane. Each one has a pid and a bounded
  mailbox, and a supervisor restarts it. The rules are one spec,
  `specs/queen/actors.t27`, built on BEAM/OTP: links, monitors, a control lane,
  one_for_one / one_for_all / rest_for_one, restart intensity and backoff. A
  runtime reaches those rules only through the spec's generated card.
- **No new loops.** Queen or swarm work gets no new `setInterval` timer, thread
  pool, worker counter or ad-hoc promise fan-out. A new concurrent piece is a
  new actor under a supervisor.
- **Replace in this order, never another:**
  1. An MVP of the actor runtime runs the same workload.
  2. Its tests pass.
  3. A benchmark runs the current loop and the actor runtime on the same input,
     measuring throughput, latency, recovery from a crashed worker, and work
     lost.
  4. The numbers are posted on #7851.
  5. Only then does the swap happen, and only if the actors are at least as good
     on every measure.

  Never swap first and measure later.
- **Where the code lives.** The Queen server lives in `gHashTag/trios`, on
  branches `queen` and `queen-runners`. `gHashTag/BrowserOS` is a fork of
  someone else's project. It holds the browser extension and nothing else: no
  Queen code, no server code, no specs, no plans.

This section is the rule's one full home. The AGENTS.md of our other
repositories point here; they do not copy it.

## Own language first

When this project publishes something about itself, it publishes in **this
project's own language and format** -- not translated into somebody else's.

Owner's rule, 2026-09-20: stop writing in other people's languages, we have our
own.

This bites on any file whose only reason to exist is that an outside tool
expects that shape: `llms.txt`, `agents.json`, `ai.txt`, `.well-known/*.json`,
A2A agent cards, `ai-plugin` manifests, OpenAPI stubs, JSON-LD blocks, a README
that restates a spec. The reflex is to write four of them in four foreign
formats, and the reflex is wrong: a project whose claim is "here is a language
worth writing" and which then describes itself in three of other people's
formats has published three documents that are not true of it.

**The move:** find the address the outside world already fetches, then serve our
own language at it. `/llms.txt` at t27.ai **is** a t27 module -- `llms.txt`
requires nothing but text, and every prose line of a `.t27` file is a `;`
comment, so it stays readable to anything that cannot compile it.

**Three qualifications, so the rule stays honest:**

- A format a resolver genuinely parses -- a sitemap, `package.json`, a lockfile
  -- is machinery, not a description. **Generate** it from our own source; never
  hand-write it into a second home for the truth.
- Code against someone else's API uses their types. Prose for a human who has
  never heard of the project uses that human's language.
- If a format demands a claim we cannot back, **publish nothing**. An A2A card
  with no A2A server behind it is a false claim, and a missing file is more
  honest than a lying one.

The test: *is this file the project speaking about itself?* If yes, it speaks
our language. If it is plumbing, it speaks the plumbing's.

**Worked example, compiler-checked rather than asserted:** in `gHashTag/trinity`,
`apps/website/public/t27/files/specs/catalog/onboarding.t27` generates
`/llms.txt` and `/agents.t27` byte-identically, gated in CI as
`check:onboarding`. The generator evaluates the spec's own `test` blocks --
`typecheck.ok` stays true for `assert 1 > 2`, so a compiler saying "this parses"
is not a compiler saying "this is true" -- and re-compiles the rendered document
before writing it.

**The full rule lives in exactly one place: the `own-language-first` skill**
(`~/.claude/skills/own-language-first/SKILL.md`). It carries the consent gate for
documents addressed to other people's agents, the six negative controls, and the
`;`-alone-on-a-line trap that silently discards a `module` declaration. This
section is a pointer, not a copy -- the recorded defect in this codebase family
is the hand-copied rule that only two of its three homes knew about.

## New functionality is written in .t27 only

**Owner, 2026-10-11:** new functionality is added on `t27c` / `t27b`, and the
outdated logic that lives outside `.t27` is abandoned, not extended.

1. **Spec first, `.t27` only.** A new rule, number, threshold, limit, price,
   access decision or order of steps is written as a `.t27` spec and executed
   by `t27c` / `t27b`. It is not written in TypeScript, Rust, Python or
   hand-written Zig.
2. **Existing logic outside `.t27` is legacy.** It is not extended. When it is
   touched for a fix, the rule moves into a spec first and the host keeps only
   plumbing.
3. **Plumbing may stay in the host language**: transport, HTTP, database
   drivers, rendering, wiring. Plumbing never decides a rule. A host function
   that only looks like a rule is a defect, not plumbing.
4. **Concurrency uses the actor model of `specs/queen/actors.t27`** (pids,
   mailboxes, links, monitors, supervisors), not hand-written threads or
   queues.
5. **A claim that `t27b` can host a runtime is verified by running it.** Where
   it cannot yet, the existing host stays as a thin transitional host and the
   gap is recorded as an issue, not hidden.

## Number formats: TNF and the numeric papers (owner, 2026-10-20)

Papers: TNF (Vasilev, 2026-08-11), arXiv:2606.05017 GoldenFloat, arXiv:2606.09686 Golden Ruler. Digests: `specs/numeric/paper_claims.t27`.

**Which format where**
1. Numeric SSOT is `conformance/FORMAT-SPEC-001.json` + `specs/numeric/gf16.t27` (L6). Never restate a width, bias or range in prose or a second spec; read the spec.
2. Width rules: GF `E = round((N-1)/phi^2)`, `F = N-1-E`; BNF/TNF `1 + E_t + M = N` (`goldenfloat_family.t27`, `tnf*.t27`). Add a new width by extending the ladder spec, never by copying one.
3. TNF exponent = `E_t` balanced-ternary trits, offset `3^E_t - 1` is the reserved special row, `e = offset - (3^E_t - 1)/2`. Fixed fields, no regime, no taper. State the budget with every width: nominal `1+E_t+M` or physical `1+ceil(E_t*log2 3)+M` (TNF16 = 19 physical bits). "Wins at equal width" without the budget is forbidden.
4. On FPGA logic that must be exact and synthesizable use Z[phi] integers, not f64 (t27b refuses f64). Value = pair `(a,b)` for `a + b*phi`; `phi*(a,b) = (b, a+b)`; products reduce with `phi^2 = phi + 1`. Size accumulators from the WORST case: fan-in grows 1 bit per doubling, depth grows 0.694 bit per layer (`specs/igla/race/phi_accumulator_growth.t27`); Z[phi] never saturates, so overflow is silent. Weight path: `specs/igla/race/phi_weights.t27`.
5. Test exactness with integers only: `phi^(2n) + phi^(-2n) = L_2n`, `S0=2, S1=3, S(n+2)=3 S(n+1) - S(n)` (`specs/numeric/lucas_accumulator.t27`). No rounding model in the loop.
6. Rounding and specials: the rounding mode is stated in the format spec, never assumed (`paper_claims.t27` rounds printed decimals half-to-even at an exact tie); one reserved special row per format; every new format ships a conformance pack (JSON + SHA-256, anchor vector `phi^2 + 1/phi^2 = 3`) under `conformance/vectors/`; a decoder and its oracle must agree bit for bit before any hardware number is quoted.

**Claim discipline (the referee findings, TNF-FINDINGS-LEDGER.md)**
7. Decode cost first: the only effect that cleared every noise band was decode-cost separation (6.08x published, 8.93x corrected). Lead with it; report accuracy second.
8. Never state a ranking margin below the stated resolution of its own measurement (TNF headline 10.2% < 11.4%). Rankings need three seeds (25-37 of 210 pairwise winners flip across five seeds of one configuration).
9. Every FPGA number names part and package, tool versions, placer, router and seed set. Placer/router choice moved Fmax up to 4.3x and flipped 32 pairwise rankings; a number without them is not a number. Pre-route yosys LUT counts are a lower bound, label them. A different part/package (fbg676 vs the AX7203 fbg484) is not the same measurement.
10. No superiority claim against posit, takum, OCP-MX or P3109 without a stated workload, sampling prior and budget. Say "depends on the distribution" when it does.
11. Every correction is dated and kept: errata, retractions and a falsification ledger (`docs/nona-03-manifest/RESEARCH_CLAIMS.md`, FL-xxx). Do not delete a withdrawn claim; mark it in place. Counts that a paper prints (109 formats, clusters) are recomputed in `paper_claims.t27` / `catalog_paper_count.t27`; a misfit is reported, not smoothed.
12. Hardware claims cover only silicon that exists: the bench is the ALINX AX7203 (`fpga/HARDWARE_SSOT.md`); no die exists for the GoldenFloat paper's withdrawn TTSKY26b submission.
13. Sampling a range uniformly in binades favors flat-precision formats; disclose the prior (`rng.integers(-38, 39)` was the TNF default).
## Brand visual: the owner's formulas orbit the 27-petal logo (owner, 2026-10-20)

The signature image of the project, on every home surface (t27.ai main page, the T27 OS home, the FPGA HDMI home): the 27-petal logo in the centre, and the owner's formulas -- physical constants predicted from integers with phi, pi and e, `V = n * 3^k * pi^m * phi^p * e^q` (Vasilev, Pellis, Olsen, "The Sacred Formula", `research/trinity-pellis-paper/`) -- floating around it as in zero gravity, drifting outward on a golden spiral (golden angle 360/phi^2 degrees), and pushed aside softly by the pointer.

1. **Formulas come from the SSOT, never typed into a page.** Text, value and error come from `specs/physics/formula_registry.t27` (69 formulas, sector, complexity, error) and `specs/physics/pellis-formulas.t27`; the precision check is `specs/math/pellis_precision_verify.t27`. A page that hand-copies a formula is a second home for the truth (DRY).
2. **Only verified formulas fly, each with its error.** Show a formula only when its registry tag is VERIFIED, with its measured deviation (for example "-0.62%") beside it. A formula marked conjecture or failed does not appear in the brand visual; honesty is part of the image.
3. **The motion is a .t27 law, one for every platform.** Spiral radius, angular speed, drift, the pointer push and the limits live in one spec (extend `specs/t27f/petal_menu.t27`, which owns the 27-petal geometry) with tests; the site, T27 OS and the FPGA draw from it. No hand-written animation logic in TS, Swift or Verilog.
4. **Calm and legible.** Formulas never cover the logo or the petals' hit areas, never overlap each other, and slow down near the pointer instead of fleeing; respect reduced-motion settings (static orbit). Black ground, matte glass, formulas in white at reading size.
5. **Science first.** Clicking a formula opens its card: the expression, the predicted and measured value, the deviation, the source (CODATA or PDG) and the paper. The visual invites a check; it never claims more than the registry proves.

## Epic progress posts

Owner, 2026-10-26: every epic and every initiative (issue -> epic -> initiative, the label
`initiative`; the three most prioritized initiatives are pinned on the issues page) carries
public progress posts in one house format: a `.t27` card with the percent, the breakthroughs
and the blockers, redrawn after every iteration. Claude drafts, the owner approves.

This is a pointer, not the rule. The rule lives in the skill `epic-progress-posts`; the
publication path in the skill `tri-blog` (a `blog` subcommand of the built `tri` does not exist
yet: #12630); the card spec is the one those skills name; the first dashboard run this way is
#12387; #12629 filed this section.
