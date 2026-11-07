# Cost and cache: inventory, contract, benchmark protocol (2026-11-07)

Owner ONESHOT of 2026-11-07: find the caching practice that already exists, put it under one
contract, and make every agent runtime (T27 OS agents, DSH, Claude Code, later runtimes) a consumer
of that contract instead of a second cache.

The law lives in two specs. This page is the inventory behind them and the measurement protocol;
it restates no rule.

| What | Where |
|---|---|
| The contract (SSOT): kinds, keys, scope, lifetime, privacy, budget, reuse, eligibility, evidence, failure, claims | `specs/t27os/cost_cache_contract.t27` |
| The middleware: run record, metrics, paired claim, ledger line, request plan, DSH id mapping, completion report | `specs/t27os/cost_cache_adapters.t27` |

Nothing outside these two specs and this page was changed: the DSH service, the LM Studio route, the
NVIDIA configuration, `parser_fixtures.t27` and the pre-existing staged `.t27` files are untouched.

## 1. Inventory

Classes: **EXISTING** = the mechanism exists, has a caller and does its whole job there;
**PARTIAL** = it exists and has a caller but covers only part of what a cost/cache law needs;
**SPEC_ONLY** = a `.t27` law with tests that no running host is known to call; **MISSING** =
searched for and not found. The caller column names `.t27` callers found by grep; whether that
caller runs in a live host was checked only where the row says so (t27c, the T27 OS app, the pty
server).

### 1.1 LLM request path (the subject of the contract)

| Class | Source | Caller | Test evidence | Gap |
|---|---|---|---|---|
| SPEC_ONLY | `specs/t27os/router_cache.t27`: usage normalization (Anthropic and OpenAI schemas), cache class MISS/HIT/UNKNOWN, opaque key alphabet, permille, ledger line | `router_stream`, `router_glue`, `router_runtime` (all specs) | 17 spec tests | `router.t27` states nothing below it is wired; no live host reads it |
| SPEC_ONLY | `specs/t27os/router_stream.t27`: streamed usage accumulator | `router_glue` | 9 spec tests | not wired |
| SPEC_ONLY | `specs/t27os/router_glue.t27`: pin key, unknown reason, attempt line | none live | 7 spec tests | not wired |
| SPEC_ONLY | `specs/t27os/router_runtime.t27`: route chain, sticky key, attempt record (PR #13157) | none live | 7 spec tests | not wired |
| SPEC_ONLY | `specs/t27os/rc_ledger_line.t27`: frozen v2 ledger line | none found | 6 spec tests | numbers UNKNOWN=0, HIT=1 against router_cache's MISS=0, HIT=1, UNKNOWN=2 (seam, section 4) |
| SPEC_ONLY | `specs/t27os/provider_router.t27`: walk on 402/429/529 | router specs | 7 spec tests | not wired |
| EXISTING | `specs/t27os/keys.t27`: key-master failure classes and 30 s rate cooldown | `pty_server.t27`, `ladder_serve.t27` (T27 OS hosts) | 115 spec tests | classes cover keys, not request reuse |
| PARTIAL | `specs/t27os/ladder.t27`, `ladder_serve.t27`, `ladder_speed.t27`: rung ladder, probe max_tokens 240, completion-token reader, sticky last-good rung | `glass_window.t27` (the T27 OS app) | 15 + 31 + 4 spec tests | counts completion tokens only; no cache class, no paired measurement |
| PARTIAL | `specs/tri/dsh_practice_adoption_plan.t27`: practice #11 token/cost/latency accounting ADOPTED (usage on 16/16 messages), #12 routing and #13 compaction DEFERRED | `specs/crons/mac-dsh-godmode-supervisor.t27` | 10 spec tests | no price field, `saving_measured` false; a 20000-token window ran 4 tool calls for a 2-call task |
| PARTIAL | `specs/api/tri_api_loop.t27`, `tri_api_session.t27` | `tri_api_context.t27`, `agent.tri-api.t27` | 7 + 9 spec tests | usage recorded as 0/0, no retry rule, lists prompt caching as unsupported |
| SPEC_ONLY | `specs/provider/call.t27`: NVIDIA chat/completions request bytes | none found | 3 spec tests | no retry, no usage read |
| EXISTING | `specs/t27os/share.t27`: the one redactor in the tree | `keysync_rules.t27` (used by `keysync.t27`), now the contract | 18 spec tests | nothing in the LLM path called it before the contract |
| SPEC_ONLY | `specs/tools/mcp_protocol.t27` (60 per minute limiter), `specs/t27mcp/tool_schema.t27` | MCP specs | 5 + 12 spec tests | rate only; no tool-result reuse |
| PARTIAL | `specs/crons/mac-dsh-zai-rotate.t27`: z.ai 1113 balance vs 1305 overload | none found | 1 spec test | failure classes for one provider only |

### 1.2 Non-LLM caches (patterns reused, scope not extended)

| Class | Source | Caller | Note |
|---|---|---|---|
| EXISTING | `specs/verified/digest_cache.t27`: reuse a file hash while path, size, mtime, ctime, inode and version are unchanged | `bootstrap/src/service.rs` (t27c, #8805) | the stat-keyed invalidation the contract's IMMUTABLE kind follows |
| SPEC_ONLY | `specs/tri/t27b/diff_cache.t27`, `specs/lab/lab_t27b_cache.t27` | no live caller found | fnv64 content keys, which the contract reuses (`tri::t27b::blockers::fnv64`) |
| SPEC_ONLY | `specs/tri/collections/lru_cache.t27`, `lru.t27` | collections | generic structure, not an LLM cache |
| SPEC_ONLY | `specs/t27f/frame_cache.t27`, `specs/t27os/text_cache.t27`, card cache in `specs/t27os/dash.t27` | T27F and UI specs | rendering caches, out of scope |
| out of scope | `specs/policy/budget_discipline.t27` (foreign-line budget), `specs/t27f/token_floor.t27` (energy infographic), `specs/tri/t27b/usage.t27` (CLI help) | | name matches only |

### 1.3 Outside the repository (read, not modified)

| Class | Source | Note |
|---|---|---|
| EXISTING | DSH web profile (`~/.dsh/profiles/web/cordis.patch.yml`) | default provider `local-lmstudio`, model `qwen/qwen3-4b-thinking-2507`; the `t27-lagger` provider on 127.0.0.1:3131 lists rungs with their windows (LM Studio qwen 32768, maxTokens 8192; glm-5.3-flash 16384; gemma4:31b-cloud 131072; openrouter/free 16384) and one paid rung with a unit price |
| EXISTING | DSH session store (`~/.dsh/storages/session_projcache/`) | DSH's own session cache; contents not read |
| EXISTING, foreign | `~/.t27os/bin/t27os-cost-watchdog.sh`, `t27-lagger.mjs`, `ladder.mjs` | a hand-written per-request cost constant and a daily budget; not t27, not changed, not a source of truth |

### 1.4 MISSING (searched, not found before this ONESHOT)

A provider prompt-cache implementation; a stable-prefix rule; a tool-result cache; a context-window
budget law; a compaction policy; a price table; LLM retry beyond the key master and the provider
walk; hooks for token accounting; any memo, semantic or embedding cache; any LM Studio spec.

The contract now covers the stable-prefix rule, tool-result reuse, the context budget, the retry
classes and the accounting record. It deliberately does **not** add a price table (a tariff is a
caller's sourced input), a semantic cache (disabled, R7) or a compaction implementation (the budget
only says when compaction must come first).

## 2. Integration status

A spec alone is not integration: integration means a running host calls the layer.

| Runtime | Status | What exists | What is left |
|---|---|---|---|
| LM Studio | NO | `ad_plan` keeps qwen's budget (10373 + 256 fits 32768; 32600 clamps to 168; 32760 compacts first); the record counts prompt, completion and latency; the reply `usage` has no cache field, so the record reports no cache class; the server log does print a `Prompt cache restore` line per send (observed, see section 3), which is not a measured saving | a host that calls `m_add_reply` per reply and writes `m_line` |
| NVIDIA | DEFERRED | route UNVERIFIED, no hints; auth, timeout, rate and validation classes kept apart (`cc_fail_of`) | a documented and measured NVIDIA cache before any hint; NVIDIA configuration untouched |
| Claude Code | DEFERRED | the Anthropic record reads input, cache_creation, cache_read and output tokens; the paired test shows a 9020 to 20 processed-input drop | a transcript reader in a host; the system prompt and tools are Claude Code's, not ours to reorder |
| DSH | NO | `dsh_route_of_provider` maps provider ids onto contract routes (unknown ids map to no route) | a DSH-side call; the working service stays as it is |
| T27 OS router | spec layer only | the router specs already speak router_cache, which the contract reuses | the router is not wired (section 1.1) |

## 3. Benchmark protocol (the first measurable result)

A cache never replaces the context budget (R2). For qwen with a 32768 window and a request of
10373 + 256 tokens, a cache may cut reprocessing, but max_tokens, compaction and session recovery are
still needed: `cc_budget` is checked on the total input, cache reads included.

1. Pick one bounded task with its own check (a fixed expected answer or a test that passes or fails).
2. Fix task id, model id (an alias in the key alphabet: a model id holding `/` is written empty),
   route and max_tokens. Both runs must share all four (`m_comparable`).
3. Baseline run: `m_begin`, one `m_add_reply` per answered request with the host-measured latency and
   `cc_fail_of(status, timed_out)`, one `m_add_decision` per tool call or context item, `m_end` with
   the task's check, then write the `m_line` CSV line (`cc1,...`, header in the adapters spec section 3).
4. Follow-up run: the same task, unchanged stable prefix, same parameters; write its line.
5. Claim only through `m_claim` (which calls `cc_claim`), per metric:
   - `MET_INPUT`, processed input (total minus cache reads), needs a provider that reports cache
     reads (Anthropic, OpenAI-compatible with `cached_tokens`);
   - `MET_TOTAL_INPUT`, for context reuse (fewer tokens resent), any route;
   - `MET_LATENCY`, the LM Studio signal (a local server may reuse its KV cache; only a paired timing
     shows it).
6. Any failed request, an unknown check, a different parameter or a failed check gives NOT_MEASURED,
   NOT_COMPARABLE or MEANING_CHANGED, never SAVED. Cost needs sourced tariffs (`m_cost_micro`).

Recorded so far: **no paired run**. MEASURED_SAVINGS is NOT_MEASURED.

Observed, not measured (LM Studio): the server log prints a `Prompt cache restore` line per send. The
six run folders under `docs/t27os/cost-cache-runs/` that hold log lines (`abba`, `anomaly`, `dose`,
`fine`, `gap`, `idle`) carry 465 such lines in three forms, 155 each: cached/uncached 770/0 (A), 768/2
(B) and 1/21 (flush), labelled HIT, HIT and MISS by the `server_cache_hit` rule (restored more than
computed). These are restore observations. They do not establish the meaning of the numbers, a cost
saving or a valid paired comparison, and the HIT/MISS label is ours, not the server's.

Follow-up (Refs #12951): verify what the restore line means (why B restores 768 and A 770, what the
1/21 flush restore is) and define the R4 paired measurement for `MET_LATENCY` (fixed task, model, route
and prefix, baseline and follow-up under `m_comparable`).

## 4. Acceptance tests

| Test | Covered by |
|---|---|
| A CONTRACT_COMPILES | `t27c parse` and `t27c typecheck` on both specs (OK, static); `a_the_contract_tables_are_total_and_the_semantic_kind_is_off` |
| B CACHE_KEY_STABILITY | `b_the_same_context_gives_the_same_key_and_one_byte_gives_another`, `identifiers_are_normalized_and_content_is_not` |
| C TOOL_RESULT_REUSE | `c_an_identical_read_call_in_scope_is_reused_and_any_change_refreshes`, `c_only_a_good_clean_read_result_is_stored` |
| D PROVIDER_CACHE_EVIDENCE | `d_a_provider_cache_hit_is_recorded_only_when_the_provider_reports_it`, `a_claude_code_pair_shows_the_prefix_read_and_claims_the_input_drop`, `lm_studio_reply_counts_tokens_and_reports_no_cache_class` |
| E AGENT_INTEGRATION | spec level only: `dsh_provider_ids_map_onto_contract_routes_and_unknown_maps_to_none`, `a_router_reply_walks_by_its_class_and_a_mixed_report_stays_unknown`, `the_plan_keeps_the_context_budget_and_hints_only_a_documented_cache`; no host integration |
| F PRIVACY_CHECK | `f_privacy_classes_fail_closed`, `b_a_secret_never_enters_a_key_not_even_hashed` |
| G FAILURE_SAFETY | `g_every_cache_error_calls_through_and_nothing_failed_is_stored`, `g_auth_timeout_rate_and_validation_are_separate_and_the_walk_matches_the_router`, `a_claim_needs_a_comparable_checked_failure_free_pair` |

Also: `the_budget_counts_cached_tokens_and_a_cache_never_makes_a_request_fit`,
`prefix_and_context_reuse_rules`, `a_saving_needs_a_baseline_a_comparable_follow_up_and_the_same_meaning`,
`the_completion_report_claims_no_saving_without_paired_runs`. 20 tests in all (13 + 7). Run
2026-11-07 with `t27b test <spec>` in a terminal tab of the owner's: contract 13 passed, 0 failed;
adapters 7 passed, 0 failed.

## 5. Known seams and follow-ups

- `rc_ledger_line.t27` numbers its classes UNKNOWN=0, HIT=1; `router_cache.t27` numbers them MISS=0,
  HIT=1, UNKNOWN=2. The contract speaks router_cache's numbers only; the seam is reported, not changed.
- Seals for the two new specs must come from a master-built `t27c` (`t27c seal <spec> --save`).
- t27b trap met here: in an IMPORTED module, a parameter whose name equals a `pub fn` of any module in
  the import closure (here `route`, from `t27os::share`) resolves to that function and the run stops
  with `unknown name t27os_share__route`; the same file passes as the root module. Parameters were
  renamed `route_id`. Filed as t27#13222.
- The tree-wide duplicate-body scan is red on a `bytes_eq` copy count (11 to 12) that neither new
  spec contains; it predates this work.
- The foreign cost watchdog under `~/.t27os/bin/` holds its own per-request cost constant: once a host
  writes `m_line`, the watchdog's number should come from that ledger, not a second constant.
