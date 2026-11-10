# VPS tri build + security baseline + NVIDIA smoke — 2026-11-11

ORDER: VPS_TRI_BUILD_AND_SECURITY_BASELINE_V4.

## Wave 1 — repo transfer (DONE, simpler than planned)

The staged `/root/t27-build/t27-build.bundle` (64 MB, 4254 refs) ALREADY
contains the gateway lane HEAD `409e57fd75` (verified locally by fetching the
bundle: `refs/bundle/acceleration-v9-merge` is an ancestor, and the commit
object itself is present via `worktrees/mcp-m0/HEAD`). No incremental bundle
was needed; nothing was pushed. Note: the VPS copy of the staged bundle was
REPLACED mid-session by a parallel writer (18 MB, hash differs from the copy
downloaded minutes earlier); the verified 64 MB copy was re-uploaded as
`/root/t27-build/t27-gateway-full.bundle` (sha256 `15e1d7565789…9692d`).
`git fetch` from bundles fails on the VPS ("index-pack died" with git 2.43
even when `bundle verify` passes), so the tree was transferred with
`git archive 409e57fd75 | ssh tar -x` to `/root/t27-src` (418 MB).

## Wave 2 — tri build (DONE)

`cargo build --release -p tri -p tri-mcp` on the VPS: finished in 1m 25s.
- `/root/t27-src/target/release/tri` — 13205992 B, sha256
  `63830ee5594ac72dd9266d26003dfb679e9a4996c6585fcf8c0a5ed94a1eca19`;
  `tri --help` answers (PHI LOOP CLI wrapper).
- `/root/t27-src/target/release/tri-mcp` — 1037568 B, sha256
  `a5cb09cbd1206cc9206a5482da9a42d7d6b41f9e0c6c2d8fd0c1723ed80b3b91`;
  smoke: unknown `shell.run` -> `-32601`. (tools/list / deny behavior verified
  in the earlier standalone build, same sources.)

## Wave 3 — security baseline (measured; one item owner-pending)

- UFW: **active**, default deny incoming, allows exactly 22/80/443 (+5001
  explicitly denied). The 0.0.0.0-listening bots are therefore unreachable
  externally (docker-published ports bypass UFW — noted, none are DSH).
- SSH: effective `passwordauthentication no` (10-key-only.conf wins over the
  stale 50-cloud-init.conf), fail2ban sshd jail active.
- **DSH token rotation: OWNER ACTION, still pending** — the exposed token must
  be treated as compromised until rotated; no token touched or printed here.
- Non-root service user + Caddy auth proxy (`Caddyfile.new` is staged, not
  applied): deferred to a privileged owner run — DSH web currently runs as
  root on both machines.

## Wave 4 — Ladder deploy (ALREADY LIVE)

`/root/.t27os/bin/ladder.mjs` (pid 13768) serves 127.0.0.1:3131 — loopback
only, `/health` 200: rungs `[zai, ollama, deepseek, nvidia-test]`, 5 keys,
head `glm-5.3-flash`, V1+V2+V3+nvidia-test. No public exposure; systemd unit
for it and for DSH web remains a small hardening step.

## Wave 5 — NVIDIA test smoke (GREEN)

Single POST `/v1/chat/completions`, model
`nvidia/nemotron-3.5-lightning-30b-a3b`, prompt "ответь одним словом: готов":
- **HTTP 200 in 5.25 s**, output: `готов`.
- Usage: 23 prompt / 473 completion (470 reasoning) / 496 total tokens.
- Test keys from env only; exposed key NOT used (Ladder states "Exposed key
  is retired"); no retries, no paid fallback.

## Wave 6 — synth receipt (DONE)

`specs/fpga/synth_receipt.t27` (145 lines, SynthReceipt contract) restored
and committed `59c9bf6563` on `recovery/synthspec-20261110`; t27c 4/4,
t27b 4/4 + 2 invariants; recovery-scope only, hooks green. The worktree's
other modified specs (parallel writer's) left untouched.

## Rollback

- VPS sources/builds: `rm -rf /root/t27-src /root/t27-gateway-build` — the
  staged bundles at `/root/t27-build/` remain; no services depend on them yet.
- Ladder/DSH: untouched — they predate this order.
- Local: gateway bundle `@local/t27-gateway-mcp` disable via plugin_manager.

## Next bounded actions

1. Owner: rotate the exposed DSH token; then apply Caddy auth proxy and
   non-root user in a privileged session.
2. systemd units for ladder.mjs and DSH web on the VPS.
3. Carried over: adapter a11y/screenshot budget verdict; M1.3 `b693c56d2b`
   independent verification; the misplaced `6e885b09c8` on the recov branch.
