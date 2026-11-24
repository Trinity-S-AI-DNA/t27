# FINDING: bridge_listen binds once at startup; a fast relaunch leaves T27OS with no listener

Date: 2026-11-17 15:40 +0700
Scope: `specs/t27os/browser_loopback_runner.t27` `bridge_listen()` / `glass_window.t27` startup
Status: repro measured, NO code change (owner decision: not in scope of Option A/B-v0)

## Behavior

`bridge_listen()` is called exactly once during T27OS startup (`launch_bridge_listen` gate).
If the bind fails at that moment (previous instance still quitting, socket not yet
released), `fd = -1` and the listener is never retried for the life of the process.
The app runs normally otherwise; only `127.0.0.1:47131` stays silent.

## Repro (measured 2026-11-17, worktree dsh-37e5a3d6-f1bd, dev bundle ai.t27.os.dev 0.3.1/8351+)

1. T27OS pid 70007 listening on 47131. `osascript quit`, sleep 3, `open` again.
2. New pid 73300 starts 15:36:27, runs normally (S, ~14% CPU, window up).
3. `lsof -iTCP:47131 -sTCP:LISTEN` empty for 40+ s; `curl` exit 7 (refused).
   Process never recovers.
4. Control: quit, wait until `ps` shows no T27OS AND `netstat` shows no `.47131`
   (about 2-6 s), then `open` -> pid 76179 LISTENs immediately; GET 200 JPEG;
   POST input roundtrip PASS.

## Candidate behaviors (decision needed later)

- fail fast: if bind fails, log one diagnostic line and keep fd -1 (current behavior,
  silent today -- add the log line only);
- bounded retry: retry bind N times over M seconds during startup only;
- explicit diagnostic surface: `X-T27-Bridge: down` header or status file so agents
  can distinguish "no listener" from "listener wedged".

## Constraints noted by owner

Retry may hide a real port-release problem or race the dying process; do not change
`bridge_listen`, specs or seals until a separate OK. This file is the finding record;
a GitHub issue is to be filed only on owner approval.
