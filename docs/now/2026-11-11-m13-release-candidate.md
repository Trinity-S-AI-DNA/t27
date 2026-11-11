# M1.3 release candidate — VPS acceptance complete — 2026-11-11

ORDER M13_MERGE_AND_RELEASE_V14 final state. The M1.3 merge into the evolved
master law is COMPLETE and ACCEPTED on both machines. Local evidence tag:
`m13-candidate-20261111` on branch `m13-release`.

## Commit stack (branch m13-release, parent origin/master 99067e5d92)

1. `6777fa1dbd` — cherry-pick of the M1.3 landing b693c56d2b with the five
   conflicts resolved (amendment grafted onto the #13063-evolved law).
2. `5fa2ee13d4` — single budget accounting (fixed the graft's double-count).
3. `9f0b8df09d` — five gitignored gen mounts restored (fpga_receipt.rs from
   specs/fpga/synth_receipt.t27, experience_gate.rs, bitstream_reuse.rs,
   gen_hash_cache.rs, suite_jobs.rs).
4. `a6ea537391` — portable tool resolution (OPENXC7_* env -> PATH -> bare
   name; zero home paths).
5. `2c381a58b4` — which/repo_root pub(crate) visibility.

## VPS acceptance (measured, /root/t27-m13-final)

- `cargo build --release -p tri`: 50.57 s; tri 13206224 B, sha256
  `376dee8679854aacba95ab54ab51b557e973785b2dffb09152f0de6e7a166120`.
- `cargo test --release -p tri synth_spec`: **13 passed, 0 failed**.
- C gate (gen/c compiled, hooks/CI path): over-cap row exit 1 (cap message);
  boundary row exit 0 with "host-boundary exception applied" recorded.
- Hashes match the local seal: spec `cb79dda8…`, gen_c `20902e5b…`.
- Local: `t27c test` 47/47 (zig projection), synth_spec tests green, C gate
  both paths verified.

## Compiler defect (HOLD context)

The gen-c lowering defect diagnosed earlier (reason/classify returning 0 for
standalone paths on the C path, documented in
docs/now/2026-11-11-genc-budget-lowering-defect.md) is PRE-EXISTING on
master and out of scope for M1.3 — filed to the owner for #5980. The M1.3
acceptance here rides the gen/c C path that CI actually runs, plus the
zig-projection suite locally.

## Owner gate remaining

Push of `m13-release` to origin and the release act are owner policy.
Everything needed: branch + tag exist locally; nothing pushed.
