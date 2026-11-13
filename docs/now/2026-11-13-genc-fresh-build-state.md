# #13630 update 2 — fresh compiler verified; NEW zig-test blocker — 2026-11-13

Fresh t27c build (Nov 13 19:55+07) verified against both repros (comment
6855277245 on #13630):

## Defect 2 — STILL PRESENT

Fresh gen-c emits `return ("internal calls " + intra);` (in-source,
deterministic); compiled C `meta(3)` returns `"ernal calls "` (pointer
shifted 3 bytes into the literal). Zig projection formats correctly.
Artifacts: /tmp/d2fix.c; StrNum spec preserved at
`.claude/worktrees/zig-lowering-diag/repro/strnum.t27`.

## NEW BLOCKER — zig test lowering hang in the fresh build

The fresh build's zig TEST lowering does not finish: `zig test
--test-no-exec` of the 11-line StrNum spec burned 50+ CPU-minutes at ~100%
(killed after 55 wall-minutes; a queued second instance never progressed
behind the shared zig cache lock). The 16:26-era build compiled the same
shapes in seconds. This blocks ALL zig-projection test runs under the
fresh build — including master's own law suite and the M1.3 re-acceptance
loop. A 50-CPU-minute run was killed to protect the machine (load was
88+ under swap pressure; after the kill, load 5.8, queue clear).

## Consequences

- Defect 2 remains OPEN against #5980, now with two symptoms: (a) wrong C
  lowering (pointer arithmetic), (b) fresh-build zig test compile hang.
- The M1.3 re-acceptance loop on the fresh compiler is BLOCKED by (b)
  until the compiler team resolves the hang.
- The M1.3 released state (m13-candidate-20261111) is unaffected: it was
  accepted under the 16:26-era compiler, all artifacts published.
