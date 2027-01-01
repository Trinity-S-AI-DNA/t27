## Issues 3+4 — Restore from master to main: harness.py, coder specs, cl_loop from cl-spike (merged)

### Context
Three IGLA artifacts exist on `master` / `cl-spike` but are missing on `main`:
1. `scripts/tri_loop/harness.py` — present on `master` and `b339f8ae91`, absent on `main`.
2. `specs/igla/coder/` — 17 `.t27` files on `master`, directory absent on `main`.
3. `cl_loop.t27` — exists only on `origin/cl-spike` (commit `24f933ede`), absent on both `main` and `master`.

### Task
Restore on `main`:
1. `scripts/tri_loop/harness.py` from `master` at `scripts/tri_loop/harness.py`.
2. `specs/igla/coder/` — copy all 17 `.t27` files from `master` to `main`.
3. `cl_loop.t27` from `origin/cl-spike` at its original path.

### Boundary
- Source: `master` for harness.py and coder specs; `origin/cl-spike` for cl_loop.t27.
- Destination: `main` for all three.
- If coder specs have cross-references to other specs only on `master`, list them as follow-ups.
- If `harness.py` has import dependencies, verify they exist on `main` or note them.
- Do not create separate issue 5 — coder specs are included here.

### Success Criteria
- `scripts/tri_loop/harness.py` present on `main`.
- All 17 `.t27` files from `master`'s `specs/igla/coder/` present on `main` at `specs/igla/coder/`.
- `cl_loop.t27` present on `main` at the path from `origin/cl-spike`.
- `t27c` can parse each restored `.t27` without syntax errors.
- `harness.py` imports cleanly (or import failures documented as follow-ups).
