# /goal hard exit gate — format, mapping, pilot — 2026-11-11

ORDER: FORNET_SLASH_GOAL_EXIT_GATE_V1. The DeepSeek Harness goal mechanism
(`create_goal` / `update_goal` + automatic continuation rounds) IS the
implementation surface: an armed goal keeps the session working across rounds
and refuses exits that are not justified. This document pins the format and
maps the hard gate onto it.

## Wave 1 — /goal format

    /goal
      goal_id:            <host-assigned id>
      objective:          ORDER <name> + one-line outcome
      epic_list:          [epic_id, ...]        (GitHub epic/issue ids)
      acceptance_criteria:
        - epic_id: what verifies it (tests, hashes, artifacts)
      release_gate:
        - epic_id: merge + release evidence required to call it done
      exit_condition:     ALL epics 100% AND released
      max_goal_rounds:    <bounded loop length>
      fallback:           none — blocked is reported, never a partial exit

## Wave 2 — epic tracking (mapping)

- The objective text carries the epic list verbatim, so the tracker (GitHub
  epics/issues) and the goal cannot drift apart.
- The agent cannot exit: `complete` is refused by the host unless the agent
  gathers and reports evidence for every epic; the goal stays armed and the
  runtime re-prompts the session each round otherwise.
- An epic counts 100% ONLY after its release gate evidence exists.

## Wave 3 — release gate (hard)

- "done" = merged by owner policy AND released (artifact/release evidence).
- The agent may set `blocked` only for a condition persisted across >= 3
  goal rounds, with the concrete condition stated — never as a partial exit.
- Everything else keeps the goal armed: the loop continues.

## Wave 4 — agent loop

/goal becomes the primary driver: each session opens with its goal; the host
re-invokes the session every round until `exit_condition`. Manual herding
disappears — the goal, not the human, holds the agent.

## Wave 5 — pilot (RUN, this session)

Epic set: M1.3 landing verification (the carried-open item).

- Epic M1.3-VERIFY: independently verify the claimed landing `b693c56d2b`.
- Evidence gathered: commit exists on `lane/synth-spec-candidate-1`; ONE
  commit carrying `cli/tri/src/fpga_synth_spec.rs` (1064 lines) + the amended
  `specs/policy/own_language.t27`/`gen/c/policy/own_language.c` + the
  foreign-exceptions entry `host-boundary: cli/tri/src/fpga_synth_spec.rs`
  quoting the owner's 2026-11-10 approval; the lane's dirty WIP (`fpga.rs`,
  `foreign_only.rs`) explicitly NOT included. Structural verification PASSES.
- Release gate: NOT satisfied — the commit is not merged to master and not
  released (merge is owner policy; this session must not push or merge).
- Pilot result: the gate HELD — the epic cannot be marked done, so the pilot
  goal stays armed instead of exiting. This is the mechanism working: no
  partial exit despite the epic being 90% verified.

## Wave 6 — scaling step

- The Fornex agents already run inside DeepSeek Harness sessions (DSH web on
  the VPS, 127.0.0.1:3081). Scaling = open each agent session with its /goal
  in this format (epic list from the tracker, release gates named) and let the
  armed goal drive rounds; `max_goal_rounds` bounds runaway loops.
- Pilot-then-scale: one agent, one epic set first (this document's pilot is
  the local instance); a VPS-side pilot needs one session opened there with a
  goal whose epics point at the VPS deploy epics (Ladder systemd, Caddy auth,
  token rotation — owner-gated items would exercise the `blocked` path).
