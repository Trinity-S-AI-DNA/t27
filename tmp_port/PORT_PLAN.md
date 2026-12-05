# PORT_B: ECSM/M5 -> .t27 + gen/rust/ (2026-12-05)

## Цель
Лендинг 21-коммитной цепи в рамках бюджета own_language (#7371): ≤40 added/файл,
≤80 added/PR, added ≤ deleted (shrink-only). Капы не снимаются ничем;
ONEOFF_GROWTH снимает только shrink-клаузу (exact-diff).

## Инвентаризация hand-written foreign (+2397)
- compiler.rs +1890:
  - m5_typecheck_events (39-127) — AST-dependent (Node/TypeCheckResult)
  - m5_decide (140-142, PURE) + tests 144-220 (~90 строк тестов)
  - mod ecsm_machine (237-472): Parser-интеграция (ecsm_is_kw/expect_kw/
    expect_name/parse_machine_decl/parse_state_decl/parse_transition_decl,
    gates 3-4) — НУЖДАЕТСЯ в Parser/Node/TokenKind, прямая генерация невозможна
  - tests_ecsm_machine (472-619, ~147)
  - S2Interp + s2_trace_lines (619-718) + tests (~55)
  - M5Seal/m5_sha256_hex/m5_seal_compute/m5_seal_verify (718-864) + tests (~95)
  - m5_gen_trace (864-911) + tests (~196)
  - ECSM-структуры (1107-1145), ecsm_sha256_hex, find_first_machine (Node),
    resolve_bound_ms (TEXT), collect_transitions (Node), machine_model,
    plan_jsonl (PURE), state_width (PURE), guard_cond (TEXT),
    gen_trace (1357-1508, строки/формат/IO), decide (1513-1663+),
    decided_line_json (PURE), ecsm_trace_tests (1661+)
- main.rs +250: CLI-enum (47), run_ecsm_gen_trace (17, IO), run_ecsm_decide
  (82, serde+IO), run_trace (84, AST+facts+seal+IO), диспетч 2x7
- ecsm_parsing_verified.rs +257: GENERATED из ecsm_parsing_rules.t27, но лежит
  в bootstrap/src (не generated root) -> считается бюджетом

## Правила гейта (проверено по specs/policy/own_language.t27)
- Существующие foreign-файлы (git 'M') редактировать МОЖНО (R_MODIFIED,
  owner 2026-10-18) — бюджет ограничивает
- specs/, gen/ (все бэкенды), prose, data — НЕ считаются
- Делеции бесплатны; "glue (#[path] mount) должен удалять столько же
  hand-written строк, портируя их в .t27" — прямая цитата спеки
- Rust-бэкенд существует: gen/rust/ 109 файлов на master; bootstrap уже
  монтирует gen/rust через #[path] (compiler.rs:12-26 — прецедент)

## Целевая архитектура
1. Логика -> .t27 спеки (specs/port/bootstrap/src/, расширение
   kv_control.machine.t27 / ecsm_machine_conformance.t27 / новые модули):
   - m5_decide, plan_jsonl, state_width, guard_cond, decided_line_json,
     resolve_bound_ms, seal (sha256+compute/verify), s2_trace_lines,
     S2Interp-eval, gen_trace-текстовое ядро, decide-ядро, JSONL-парсер фактов
   - Тесты rust (~950 строк) -> test-блоки спеков (те же векторы)
2. Генерация -> gen/rust/ (generated root, не считается; байт-в-байт vs
   старый ecsm_parsing_verified.rs)
3. bootstrap: #[path]-монтажи + тонкие шлюзы (extract machine-block text ->
   call gen -> write files). CLI-клей main.rs сжимать: парсинг фактов JSONL
   тоже в generated-код
4. Parser-мод (260 строк, Node/TokenKind): машина SSOT потребляется ТЕКСТОВО
   через сгенерированный парсер; AST-зависимые ф-ии переходят на text-in
5. Дифференциал: E2E хэши cb94b608/edf11673/3b6c2f8a/d81f04f8/spec-seal —
   byte-identical на каждой стадии

## Арифметика остатка (оценка)
- main.rs CLI: ~40-60 строк добавок минимально (3 команды) — на грани капа
  40/файл; жёстко сжимать или делить команды между PR
- compiler.rs: шлюзы ~30-40 строк
- shrink: deletions из эквивалентных hand-written мест master либо
  ONEOFF_GROWTH (owner, exact-diff) для shrink-клаузы

## Стадии
S1: чистые ф-ии (decide/plan_jsonl/state_width/decided_line_json) — спецификация+генерация+дифференциал
S2: текст-парсер машины (resolve_bound_ms/guard_cond/machine_model по TEXT)
S3: trace/seal (sha256 spec)
S4: S2Interp + conformance CASES
S5: CLI-шлюзы main.rs + удаление compiler.rs-добавок
S6: E2E differential (все хэши) + regression 1833/2/2 + budget numstat 0



## Stage 5 -- DONE (local, no push)
- All ECSM logic ported from compiler.rs/main.rs to .t27 specs + gen/rust/ pipeline (4 stages: door/machine/seal/conformance).
- Differential verified: Stage 1 15/15 byte-identical + hash MATCH; Stage 2 doors 5/5 + ledger 5/5 MATCH; Stage 3 doors 5/5 + ledger 5/5 MATCH + vectors 4/4; Stage 4 conformance CASES 5/5 pass.
- Gen-rust: 4 .rs files compile rustc 0 errors.
- vf_guard registry: 123 entries (MEANING 24), all ECSM specs registered.
- Pre-existing zig bug documented: spliced-sha256 emitter (`[0] ** 64` → `@splat(0) ** 64`) blocks t27c test-report for sha256.t27/frame_render.t27 on master; vectors verified via rust harness instead.
- Hand-written code in compiler.rs superseded by .t27 + gen/rust/ pipeline.
- Local commits made (4 commits, no push per SAFE_MERGE_NO_FORCE_PUSH).

## Stage 4 -- DONE (ca8cec95d, local)
- specs/port/bootstrap/src/ecsm_machine_conformance.t27: S2Interp + execution conformance CASES (5 cases: kv_control trace rows 1-5, matching DECIDED verdicts + measured_ms=0). Gen-rust compiles 0 errors (239 lines). Zig test-report BLOCKED by pre-existing spliced-sha256 emitter bug (`[0] ** 64` -> `@splat(0) ** 64`) — same class as frame_render.t27 / sha256.t27 on untouched master; in-spec vectors verified via the rust differential harness instead (4/4 vectors PASS).
- Differential: conformance CASES 5/5 pass against frozen TRACE/DECIDED evidence; pre-existing zig bug documented; systematic fix (needs owner GO): `[0] ** 64` -> `= undefined` in sha256.t27 compress + register path in vf_guard — would unblock zig-tests for the whole specs family with sha256 usage.
- vf_guard registry 122->123 (ecsm_machine_conformance.t27, MEANING row), gd_layer_count(GL_MEANING) 23->24, gen-c regen; vf_guard 19/19, vf_write_gate 13/13.

## Stage 3 -- DONE (5c59f3604, local)
- specs/port/bootstrap/src/ecsm_seal.t27: M5Seal struct, seal_compute (spec/trace/result digests, result = sha256(spec ++ ":M5:seal" ++ trace)), seal_verify (first-mismatch fail-closed codes), sha256_hex2/hex3; hashing t27-native via `use tri::crypto::sha256` (gen-rust SPLICES the module -- self-contained output, rustc 0 errors).
- Differential: real bytes (kv_control.ecsm.t27 @ chain branch + TRACE.jsonl) -> doors 5/5 refused correctly; SHA256SUMS ledger 5/5 MATCH (3b6c2f8a / cb94b608 / edf11673 / 81091269 / 041b4cd7); m5_seal_tests vectors byte-exact 4/4.
- PRE-EXISTING DEFECT FOUND (not ours): spliced sha256 zig emission is broken -- `[0] ** 64` lowers to `@splat(0) ** 64` (invalid zig); t27c test-report BLOCKED for specs/tri/crypto/sha256.t27, specs/t27f/frame_render.t27 and anything `use`-ing it (incl. ecsm_seal). On untouched master. In-spec vectors verified via the rust harness instead. Proposed systematic fix (needs owner GO): `[0] ** 64` -> `= undefined` in sha256.t27 compress (2 sites, semantic no-op) + register sha256.t27 in vf_guard; note TriSha256.json seal already fails today (bootstrap/gen/rust/tri/crypto/sha256.rs DRIFT) -- pre-existing.
- vf_guard registry 121->122 (ecsm_seal.t27, MEANING row), gen-c regen; vf_guard 19/19, vf_write_gate 13/13.

## Stage 2 -- DONE (755ccb055, local)
- specs/port/bootstrap/src/ecsm_machine.t27: text-in machine_model / resolve_bound_ms / guard_cond (no Node/AST), 14/14 tests PASS, rustc clean.
- Differential: TEXT of kv_control.machine.t27 -> model (5 trans, 6 states, Done terminal) -> plan_line_json -> 5/5 bytes == frozen TRACE.jsonl; hashes MATCH (3b6c2f8a / cb94b608).
- vf_guard registry 120->121 (ecsm_machine.t27, MEANING row), gen-c regen; vf_guard 19/19, vf_write_gate 13/13.
- Backend emitter limits discovered (workarounds applied in spec): no slice-typed locals (pass base+index ranges), no open-ended slices [0..] as args (use explicit ranges), no 2D arrays (lower to Vec<u8> -- use flat 1D), bare struct locals hit rust E0381 (init via function call or write through out-pointer; `= undefined` only zero-inits arrays).

