# OWNERS — bootstrap/stage0/

## Primary

**B-Builder** — stage-0 bootstrap pipeline; **S-Seal** — integrity of `FROZEN_HASH`.

## Contents

- `FROZEN_HASH` — SHA-256 seal of the compiler snapshot for the current ring baseline: one `<sha256> <path>` line per `*.rs` file of `bootstrap/src/compiler/`, sorted by path (seal v2, `FROZEN.md` section 4) (see `docs/nona-01-foundation/SEED-RINGS.md`, `docs/nona-01-foundation/GOLDEN-RINGS-CANON.md`).

## Dependencies

- `bootstrap/src/compiler/*.rs` (hashed artifacts; every file of the directory is sealed, and an unsealed or missing file fails the build).
