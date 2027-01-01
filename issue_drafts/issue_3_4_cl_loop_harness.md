## Issues 3+4 — Restore cl_loop.t27 + harness.py from other branches (merged)

### Context
- `cl_loop.t27` exists only on branch `origin/cl-spike` (commit `24f933ede`), absent on both `main` and `master`.
- `scripts/tri_loop/harness.py` is present on `master` and `b339f8ae91`, absent on `main`.
- These are IGLA artifacts that need to be ported from `master` / `cl-spike` to `main`.

### Task
Restore on `main`:
1. `cl_loop.t27` from `origin/cl-spike` (commit `24f933ede`).
2. `scripts/tri_loop/harness.py` from `master` (or `b339f8ae91`).

### Boundary
- Both paths are in scope: `cl_loop.t27` location and `scripts/tri_loop/harness.py` location must be identified on the source branches before copying.
- If `cl_loop.t27` has dependencies on other files present only on `cl-spike`, list them in the resolution.
- If `harness.py` has import dependencies, verify they exist on `main` or note them.
- Do not create new issue 5 (coder specs) — handled separately.

### Success Criteria
- `cl_loop.t27` present on `main` at the correct path.
- `scripts/tri_loop/harness.py` present on `main` at `scripts/tri_loop/harness.py`.
- `t27c` can parse `cl_loop.t27` (or `t27b` can run it) without syntax errors.
- `harness.py` imports cleanly (or import failures documented as follow-ups).
