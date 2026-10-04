#!/usr/bin/env python3
"""
The compiler-core seal reduced to one 64-hex digest, for the NMSE manifests.

bootstrap/stage0/FROZEN_HASH (seal v2, FROZEN.md section 4) holds one
`<sha256> <repo-relative-path>` line per *.rs file of bootstrap/src/compiler/,
sorted by path, and bootstrap/build.rs refuses to build unless every line
matches its file and every file has a line. An NMSE manifest names the
compiler that produced it in a single `seal_hash` field, so the seal is reduced
to one digest:

    seal digest = sha256 over the seal's operational lines, each written as
                  "<sha256> <path>\\n", in path order.

The FROZEN digest takes those lines from FROZEN_HASH; the LIVE digest computes
them from the files on disk. They are equal exactly when the sealed set and
every per-file hash agree, which is what build.rs enforces. Seal v1 sealed the
single file bootstrap/src/compiler.rs; while that file exists it is part of the
surface, so a v1 tree has a digest by the same rule (it is NOT the bare v1
file hash: manifests sealed before v2 carry that, and read as stale).

This module is the one implementation of the digest. nmse_gf16.py and
validate_manifest.py import it; scripts/reseal-check.sh, reseal-apply.sh and
the seal workflows call it. It does not write FROZEN_HASH: `tri reseal write`
does (cli/tri/src/reseal.rs).

Usage:  python3 repro/numerics/frozen_seal.py {live|frozen}
Prints the digest. Exits 1 with a reason on stderr if it cannot be computed.

Anchor: phi^2 + phi^-2 = 3
"""
import hashlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))

FROZEN_HASH_REL = "bootstrap/stage0/FROZEN_HASH"
SEALED_DIR_REL = "bootstrap/src/compiler"
SEALED_V1_REL = "bootstrap/src/compiler.rs"


def _is_hex64(tok):
    return len(tok) == 64 and all(c in "0123456789abcdef" for c in tok)


def digest_of(entries):
    """The seal digest of [(path, sha256)] -- order-insensitive."""
    text = "".join(sha + " " + path + "\n" for path, sha in sorted(entries))
    return hashlib.sha256(text.encode("ascii")).hexdigest()


def frozen_entries(repo=REPO):
    """[(path, sha256)] from FROZEN_HASH, or (None, reason)."""
    try:
        with open(os.path.join(repo, FROZEN_HASH_REL)) as f:
            raw = f.read()
    except OSError as exc:
        return None, "FROZEN_HASH unreadable: " + str(exc)
    entries = []
    for line in raw.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        fields = line.split()
        if len(fields) != 2 or not _is_hex64(fields[0].lower()):
            return None, "FROZEN_HASH line is not '<sha256> <path>': " + line[:80]
        entries.append((fields[1], fields[0].lower()))
    if not entries:
        return None, "FROZEN_HASH has no operational line"
    return entries, None


def surface(repo=REPO):
    """Repo-relative paths of the frozen surface, sorted."""
    out = []
    for dp, _dn, fn in os.walk(os.path.join(repo, SEALED_DIR_REL)):
        for f in fn:
            if f.endswith(".rs"):
                rel = os.path.relpath(os.path.join(dp, f), repo)
                out.append(rel.replace(os.sep, "/"))
    if os.path.isfile(os.path.join(repo, SEALED_V1_REL)):
        out.append(SEALED_V1_REL)
    return sorted(out)


def live_entries(repo=REPO):
    """[(path, sha256)] of the files on disk, or (None, reason)."""
    paths = surface(repo)
    if not paths:
        return None, "no *.rs under " + SEALED_DIR_REL + "/ and no " + SEALED_V1_REL
    entries = []
    for rel in paths:
        with open(os.path.join(repo, rel), "rb") as f:
            entries.append((rel, hashlib.sha256(f.read()).hexdigest()))
    return entries, None


def frozen_digest(repo=REPO):
    """Seal digest recorded in FROZEN_HASH, or None if it cannot be read."""
    entries, _ = frozen_entries(repo)
    return digest_of(entries) if entries else None


def live_digest(repo=REPO):
    """Seal digest of the live compiler core, or None if there is none."""
    entries, _ = live_entries(repo)
    return digest_of(entries) if entries else None


def main(argv):
    if len(argv) != 2 or argv[1] not in ("live", "frozen"):
        print("usage: frozen_seal.py {live|frozen}", file=sys.stderr)
        return 2
    entries, why = (live_entries if argv[1] == "live" else frozen_entries)()
    if entries is None:
        print("frozen_seal: " + why, file=sys.stderr)
        return 1
    print(digest_of(entries))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
