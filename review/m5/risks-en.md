# M5 review package -- risks, honestly stated

Date: 2026-12-04. Base: 611cfe1f6. HEAD: ca301cb5d.
(Russian version for the owner's local reading: local/risks-ru.md)

## Risks (by descending importance)

1. **Wiring m5_typecheck_events into typecheck_ast touches the global `t27c check` path.**
   The call sits at the end of typecheck_ast and runs for EVERY spec that has an
   events block. Specs without an events block: no-op. Risk: a spec with an
   events block that previously passed check may now fail the M5 contracts --
   that IS the goal (G1), but a full `t27c check` sweep over all repo specs has
   not been run yet (only targeted runs). Rollback: remove the 4-line call.

2. **Seal mechanics: every commit carries its own FROZEN_HASH.**
   build.rs:278 panics on any compiler.rs change until the seal is updated, so
   the seal was refreshed on every green step (otherwise the build cannot run).
   The final ceremony is one: the committed seal f66a5273 is valid against the
   final code, live==seal verified. Intermediate values lived only in
   working trees between commits and in commit history.

3. **Facts schema changed within this session** (within_ms -> measured_ms in
   the facts JSONL). Old facts files with the within_ms key now read as
   measurement=0 -> fail-closed (not a silent pass, but also not a parse
   error). Any external facts generators must switch to measured_ms.

4. **Extra events in a facts file are silently ignored** (HashMap keyed by
   transition name). A surplus facts line raises no error -- only transitions
   declared in the spec reach the trace. Considered correct (the spec is the
   source of truth), but worth noting.

5. **Full spec sweep not run.** m5_typecheck_events runs for any spec with an
   events block; verified on m5-events.t27, m5-events-negative.t27, smoke,
   drifted, bad-guards. Full `cargo test` after S1/S2: 1800 passed / 2 failed
   (both pre-existing, full-regression-after-s2.log). Full `t27c check` over
   all specs/ -- next step before push (S9).

6. **Pre-existing reds untouched**: parity_with_gen_js, vacuous_pass -- fail on
   the clean pre-S1 commit (s6-pre-existing-fails.log, 8cc485733).

## Explicitly NOT part of M5

- CI triage (G5): requires push -- waits for owner GO (S9).
- cargo fmt --check: rustfmt untrusted in this workspace -- not run.

## M5 commits (full list, base 611cfe1f6)

See commits.txt; full diff -- m5-full.diff (552 lines).
