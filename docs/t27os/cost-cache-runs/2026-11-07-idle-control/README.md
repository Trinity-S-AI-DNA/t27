# LM Studio idle control -- design only (2026-11-07)

Status: DESIGN DRAFT. Nothing has been sent. The rules are in [`protocol.txt`](protocol.txt) and
are not repeated here. They freeze when the file is hashed and the hash is stamped before the
first send; that, and the run itself, wait for the owner's word.

Refs #12951. Phase 1 (IDLE_CONTROL) of COST_CACHE_PROGRAM. Follows
[`../2026-11-07-fine/`](../2026-11-07-fine/README.md) (onset at 2 s, bracket open, load a live
confound, cause UNKNOWN).

What the run is: three arms for one dose (2 s) -- no gap, sleep 2 s, busy host 2 s -- 12 reps per
arm, one rep of each arm per block, six block orders, the same flush, B and A files, the same load
gate (below 50, before the flush only), load recorded before every send. 111 sends.

What it tests: whether the 2 s slowdown follows idle time (sleep), elapsed time (any 2 s) or what
the host does in the gap. The five outcomes and what each supports are in `protocol.txt`. None
proves a cause.

What it does not test: GPU idleness, server queue or prefill timing, a second model or host, a
real prefetch as the useful work. W2 is a busy shell loop, a stand-in.

Requests out (defaults stand if unanswered):
- Owner: the word to freeze and run. Default: hold, nothing runs.
- Owner: whether to add a fourth arm P2 (a 1-token prefetch request to the same server during the
  gap), which is nearer the T27OS policy but changes what the server holds. Default: not added; it
  belongs to phase 5.
- Owner: whether the CPU busy loop may run on the Mac beside the load already there. Default: yes,
  one core for 2 s per W2 rep, 12 reps.
