# T27 OS — GitHub issue plan (DRAFT, approval-gated; not posted)

Status: DRAFT prepared 2026-11-26 by the ONE-SHOT program lead, worktree
dsh-b17900ae-cd9f @ 6a6bc3fc4. Nothing below has been posted to GitHub.
Posting requires owner approval (approval gate). All prose English.
Umbrella anchor: Trinity-S-AI-DNA/t27 #11037 (see #11037 — never `Closes #N`
on an epic). Evidence base: T27OS-BOOTSTRAP-LEDGER.md §P1-P4.

## A. Existing issues to LINK (no duplication)
| Existing | Covers | Our milestone |
|---|---|---|
| #11377 kernel dispatcher epic | kernel.t27 dispatcher on own actors | M3/M4 |
| #10863/#8951/#11998/#9598/#12490/#9001/#13297/#8944/#14227 | toolchain, native legs, promotion wave (P1-F GitHub map) | M1-M2 dependencies, link-only |
| #14218-#14227 wave + PRs 14235-14281, PR 14166 | in-flight promotion — DO NOT duplicate | link-only |

## B. Net-new children (to CREATE only after approval)
Each: one task, Boundary/Requirements/DoD, evidence link to ledger section,
dependency named. Bodies drafted in this file; numbers TBD on creation.

1. `T27 OS boot: freestanding AArch64 ELF64 ET_EXEC emitter (t27b) + boot stub`
   Boundary: specs/tri/t27b/elf.t27 (extend), new specs/t27os/boot.t27.
   Requirements: emit ET_EXEC static image; QEMU virt (cortex-a57) boots and
   prints one marker line; `nm -u` symbol-count == 0.
   DoD: t27b test green on both specs + one local QEMU run log committed as
   receipt-style artifact; linked to ledger §P4 TASK-1; dep: none.
2. `T27 OS kernel: physical memory allocator + serial console law`
   Boundary: new specs/t27os/{serial,heap}.t27; no libc.
   DoD: echo test over UART on QEMU; heap carve/return invariants green.
   Dep: child 1.
3. `T27 OS fix P0: redaction/escaping law failures (run-proven)`
   Boundary: specs/t27os/native_log.t27 (L379, L575), native_policy.t27 (L372).
   Requirements: make the 3 named failing tests pass WITHOUT weakening them.
   DoD: t27b test 13/13 and 15/15 quoted; no test deleted or loosened.
   Dep: none; blocks M3 (durable actor events).
   Diagnosis 2026-11-28 (ledger CHECKPOINT-6d, commit 98d4e6102): two of the
   failures are spec/test disagreements rooted in a language-level gap -- T27
   string literals decode only `\n` and `\\`; `\r` stays as backslash+r
   (measured: `a\nb\\c\rd` = 8 bytes, not 7, under BOTH t27c and t27b;
   log_literal_probe.t27 matrix 6/5/11). `usage_payload(22,9)` computes 22
   bytes under both compilers (repro `usage_length_is_22` PASSES); the test
   pin `== 24` cannot hold. Remedy fork, owner-gated: (a) add `\r` (and
   likely `\t`, `\"`) to the literal escape decoder -- a compiler issue on the
   t27b/t27c escape path, filed separately, then keep the tests as written;
   or (b) correct the two test pins (plen 7->8, scratch[5] 13->92, usage
   24->22) -- NOT a weakening: the current pins encode an escape-set the
   language does not have. The order/state-pollution hypothesis of
   CHECKPOINT-6b is WITHDRAWN for this pair; only the use_probe_b bearer
   beacon remains order-sensitive (10/1/11 unchanged).

4. `T27 OS automated QEMU boot gate in lab CI`
   Boundary: Trinity-S-AI-DNA/t27os lab.yml new leg kind (build+boot+assert).
   DoD: one green receipt proves boot on a runner; judge counts FAILs.
   Dep: child 1 (later children 2-5 feed it).
5. `T27 OS device drivers + storage (post-MVP backlog)`
   Boundary: virtio-blk/ramdisk specs; out of MVP scope on purpose.
   Dep: child 2.
6. `T27 OS RISC-V / FPGA integration program (separate ISA track)`
   Boundary: no ISA blending; port specs only today (trinity_v3_riscv.t27
   correctness disclaimed; OS blocks RTL_ONLY per ledger §P1-F FPGA).
   DoD: per-target definition of done with measured tiers
   (RTL_ONLY/SYNTHESIZED/PHYSICALLY_RUN), never claimed across tiers.
   Dep: children 1-4 conceptually; independent track.

## C. Main epic body (draft)
Title: `T27 OS — Unified Native Platform & Hardware Bootstrap`
Body: goal (standalone OS: own toolchain, runtime, T27F, Queen, secure agents,
self-build); 8 invariants summary (Spec≠impl, Compile≠boot, RTL≠FPGA-run,
QEMU=verification not runtime); reuse-first table pointer (ledger §P2 matrix
26 rows); milestone ladder M1-M6 (ledger §P4); see #11037, #11377; children
list on creation.
