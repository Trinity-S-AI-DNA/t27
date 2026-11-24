
BASELINE FAILURE BREAKDOWN (checkpoint 8000, frozen v1, tail-only scoring):
  30/30 fail at parse_ok; per-task table: every prompt 124-178 tokens (>27 window),
  every failure "prose continuation (no .t27 structure)". Uniform failure class --
  no task-specific outliers, so the gap is systematic (context + corpus), not
  per-task difficulty. Table recorded in the ledger; per-task raw outputs in
  baseline_genouts/.
