# Order: TRINITY physics model in T27 OS through the live knowledge graph

Owner order, 2026-11-01 (translated from the owner's Russian draft; the owner's words are
translated, never quoted). Executor: DSH, which codes only inside T27 OS (matryoshka rule,
tracker #13020). Refs #13020, Refs #11037 (T27 OS epic), Refs #12173 (petal visualizations),
Refs #11038 (T27F map), Refs #10266 (T27F Live), gHashTag/trinity#1648 (T27F root epic),
gHashTag/trinity#1649 (specs as executable visual diagrams). Section 3a is the T27F issue map.

**Status when filed:** this is the order text. Nothing has been dispatched, built or coded
from the session that filed it. There is no DSH or Queen MCP server (measured 2026-11-01:
127.0.0.1:3080 is the DSH Web UI, not MCP; DSH headless fails at boot). The order reaches
DSH when the owner pastes section 12 into the DSH Web UI. Until then its state is
**GAP: no dispatch channel**, and T27 OS must show that, not a fake "running" badge.

**T27 OS target:** the MAP petal (letter 13, `page_kind(13) == PAGE_VIZ_GNN`, page 8) grows
a research-graph view next to the GNN work-graph page; the FORMULA orbit stays untouched.
Visual-core impact: one new page kind on an existing petal, no new petal, no new band.

---

## 1. Goal

Build, in T27 OS, an executable research model with two slices that share one graph, one
visual contract and one execution chain `.t27 -> t27b -> experiment -> trigit -> visual`:

- **Slice A, the TRINITY generations slice.** Test the hypothesis that links
  gamma = phi^-3 = sqrt(5) - 2 and the identity phi^2 + phi^-2 = 3 (equivalently
  4/(1+gamma)^2 + (1+gamma)^2/4 = 3) to the three-generation structure of fermions.
- **Slice B, the evolutionary physics laboratory.** A swarm of agents searches for
  explanations and stable regimes of a bounded physical model; `.t27` defines the executable
  laws, `t27b` runs the computations, `trigit` keeps the experiment history and provenance,
  and the visual shows discoveries, errors, uncertainty and refutations alike. The first
  bench is a bounded heat-transfer and material-stability model. It is not a reactor.

The visualization is the mandatory working surface of the research, not an illustration
added at the end. Every object the model knows is a node the operator can open in T27 OS.

## 2. Scientific premise, stated honestly

What is exact algebra (Mathematical identity):

- gamma := phi^-3 = sqrt(5) - 2, about 0.2360680 (`GAMMA_PHI` in
  `specs/port/scripts/compare_gamma_candidates.t27`; `GAMMA_LQG` in
  `specs/math/sacred_physics.t27`).
- 1 + gamma = 2/phi, so 4/(1+gamma)^2 = phi^2 and (1+gamma)^2/4 = phi^-2.
- phi^2 + phi^-2 = 3 (L5, TRINITY). The identity 4/(1+gamma)^2 + (1+gamma)^2/4 = 3 is a
  rewriting of the same fact. It is proven. It is not a derivation of anything physical.

What is observation (Physical observation):

- Three generations of fermions are observed: (u, d / e, nu_e), (c, s / mu, nu_mu),
  (t, b / tau, nu_tau). The number 3 here is measured, not computed from phi.

What is hypothesis (Hypothesis):

- That the "3" of phi^2 + phi^-2 = 3 and the "3" of the generation count are the same 3.
  No mechanism in this repository, and none in the owner's draft, derives N_generations
  from gamma. Writing "we got 3, so three generations are explained" is forbidden output.
- A5 (icosahedral) flavour models with theta_12 = arctan(1/phi), about 31.7 degrees, are a
  published family of hypotheses that give phi a role in mixing angles. Note from the draft:
  at least one such work needs four lepton generations, which conflicts with the slice A
  premise and must appear as a Refutation-conflict edge. Source status: **not verified in
  the session that filed this order**; the executor fetches and cites the paper or marks GAP.

What this repository already says about gamma (reuse, do not restate):

- `specs/physics/gamma_conjecture.t27` and `specs/physics/gamma-conflict.t27`: Conjecture GI1,
  gamma as the Barbero-Immirzi parameter, status CONJECTURAL / CANDIDATE.
- `specs/physics/gi1_analysis.t27`: pre-registered comparison gamma_phi vs gamma_1.
- `specs/physics/lqg_cs_bridge.t27`: whether gamma = phi^-3 follows from Chern-Simons
  theory; the recorded answer is NO.
- `specs/physics/chimera_best_gamma.t27`: a PDG fit, a Fit label, never a derivation.
- `docs/PHYSICS_REVIEW_PROTOCOL.md`: tiers A-D and the checklist a claim must pass before
  the word "derived" is used.

The correct formulation for the model: gamma is an architecture parameter of TRINITY; the
identity is the motif of its tripartite structure; the link to fermion generations is a
separate physical hypothesis with its own node, its own evidence edges and its own verdict.

## 3. What exists and must be reused (measured 2026-11-01)

| Surface or spec | What it is today | Use in this order |
|---|---|---|
| t27.ai/t27f/live/ | Renders the scalar plane of a recorded 24-event log through wasm; struct-path graph replay is the named next step | Target for the live graph; graph render = **GAP** until the replay lands |
| t27.ai/t27f/gnn/ | Explainer with a 17-node work-graph fixture and an in-browser GNN playground (agents, tasks, artifacts) | Reuse the GNN page shell and `work_graph.t27` provenance labels; it is not a formula graph yet |
| `specs/t27f/viz_contract.t27` | One VizState, one reducer `viz_apply`; truth levels LIVE 0, VERIFIED 1, CACHED 2, DEMO 3, UNKNOWN 4; `viz_may_claim` | Every research-graph view goes through `viz_apply`; no second reducer |
| `specs/t27f/spec_graph.t27` | Labels exact / derived / suggested / unknown (0..3); note "t27c has no graph export yet" | Label vocabulary to extend, not fork |
| `specs/t27f/work_graph.t27`, `specs/t27f/gnn_work_graph_viz.t27` | Work graph (SPEC/AGENT/TASK/ACTION/ARTIFACT), provenance EXACT/DERIVED/UNKNOWN, caps 2048/8192, refuses to grow rather than truncate | Same cap discipline for the claim graph |
| `specs/graph/knowledge_graph.t27` | VSA triple store TRKG (VECTOR_DIM 500, MAX_ENTITIES 100, MAX_TRIPLES 200) | The only knowledge-graph store; extend its edge kinds, never add a second store |
| `specs/physics/formula_registry.t27`, `specs/t27f/formula_table.t27` | Formula SSOT and its generated table (32 VERIFIED rows) | Every formula node points at its registry row |
| `specs/physics/formula_discovery.t27`, `specs/physics/sacred_lattice.t27` | Labels EXACT/MEASURED/SUGGESTED/UNKNOWN/REFUTED, chance law for fits | Confidence categories of section 5 map onto these |
| `specs/numeric/paper_claims.t27` | Claim ledger with verdicts | Pattern for the verdict node |
| `specs/t27os/labs.t27`, `specs/t27os/lab_*.t27` | The t27b lab as a T27 OS actor (fetch, build, corpus, ratchet, fuzz) | The lab actor runs the bench; no new daemon |
| `specs/queen/actors.t27`, `specs/t27os/swarm_pulse.t27` | BEAM-style actors with mailboxes and supervisors; the hourly swarm watch | The swarm of slice B is these actors; no new scheduler |
| `specs/tri/trigit/verbs.t27`, `specs/tri/handoff/handoff.t27` | trigit verbs claim/hold/release/beat/send/recv/join/board/verdict/status/land/handoff; HANDOFF ledger | Experiment provenance = trigit beat + verdict; no parallel history file format |
| `specs/tools/mcp_protocol.t27`, `specs/t27mcp/tool_schema.t27` | MCP protocol and tool schema in t27 | If a dispatch channel is built, it is built here |
| DSH MCP / Queen MCP | Does not exist | **GAP**, shown in T27 OS |
| Heat-transfer or diffusion model in `specs/` | None found (grep for heat, thermal, diffusion, laplacian, steady state hits only analog and compiler-theory specs) | **GAP**, slice B creates it |

Unavailability of any surface is recorded as a GAP node in the same graph, with the measured
reason. A missing surface is never replaced by a second graph, registry or scheduler.

### 3a. T27F: the issue map this visual builds on (surveyed 2026-11-01)

Counted in Trinity-S-AI-DNA/t27: 131 issues with "t27f" in the title (118 closed, 13 open) and
41 open issues that mention T27F anywhere; in gHashTag/trinity the root epic #1648 and the RFC
#1649 are open. The map of every track is #11038 (a container with no Boundary on purpose).

Landed, and this order reuses it:

- Core visual spec: the spec graph IR (#10020), the exporter read from real spec source
  (#10162), the derive pass with exact / derived / suggested / unknown labels (#10191), the graph
  view (#10034), the outline (#10200), readable big graphs (#10218), the hot loop (#10229,
  #10232, #10242), the surface law `frontend.t27` (#10537) and "every answer carries a T27F
  visual" (#10531).
- T27 OS: the visualization contract with the reference petal S SPECS and the 27-petal plan
  (#12174, #12199), the GNN work-graph page on the MAP petal (#12370), ten petal
  visualizations (#12289 to #12340), the live actors loop card (#12991), the live fleet panel
  (#12382).
- Live: `work_graph` (#10260), live mode over SSE (#11778), the public read-only feed
  (#12146), the looping replay (#12844). Epic #12779 (mycelium on all 27 petals) is closed as a
  container; its loop continues in #12988.

Open, and this order depends on it or must not duplicate it:

- #10266 T27F Live epic: scene / motion / display_list (#10261), hud and a11y mirror
  (#10262), face (#10264), export_video (#10265) are still open.
- #11600 T27F Live MVP (P1, queen-shaped): one Queen actor event to one `ui_plan` widget,
  measured. The live update path of the research graph is this bridge; no second bridge.
- #12988 T27F Live Actors Map improvement loop: one unowned gap per tick, Pareto order, on the
  MAP petal. The research-graph page is a gap filed into this loop as a child issue, never a
  parallel loop.
- #10861 `t27c t27f graph` / `outline` in the compilers: the "t27c has no graph export" GAP
  already has a home; Refs it, do not re-file it.
- #10554 TRI CLAW `/mcp` mounts none of the t27 tools (`t27f_graph`, `t27f_outline`,
  `t27f_view`): the MCP visual-tool GAP already has a home.
- #11632 Graph RAG mesh over the web of specs: reuses `spec_deps`; the claim graph of this order
  must not become a second mesh. If the claim store lands in `knowledge_graph.t27`, that issue
  is informed, not forked.
- #12253 the T27F diagram in the editor (LSP): its rule "pass the label through, never upgrade
  it" binds the research graph too.
- #12173 interactive visualizations on all 27 petals (open epic): the research-graph page is a
  child of this epic.
- gHashTag/trinity#1648, vision update: the same pipeline as slice B (intent, versioned world
  description, domain model and computation, renderer-neutral UI IR, T27F renderer,
  verification loop) with the same guardrails (constants alone are no simulator; a plausible
  animation is not evidence; no claim of emulating the universe; a hybrid architecture where a
  solver computes and independent references check). #1648 names few-body Newtonian mechanics
  as the first physics experiment; this order puts heat transfer first because it has a
  closed-form steady state and a stated stability bound. That choice is a Decision node with
  this reason, and few-body mechanics is the second bench, not a rejected one. #1648 also asks
  for three skills (t27f-architecture, generative-ui-research, world-model-simulation); only
  the `t27f` skill exists today, which is a GAP, filled in prose, not code.
- gHashTag/trinity#1649, the RFC: the inference levels exact / derived / suggested / unknown,
  the rule "never present a model-generated guess visually as a verified property", and the
  researcher layer that adds annotations, hypotheses and evidence without modifying the
  canonical spec. The claim graph of this order is exactly that layer.

Consequences: the research graph is one new surface row in `frontend.t27`, status SPEC until a
host draws it, so `claim_ok` refuses "made" until then; the page is a child of #12173 and a gap
of #12988 on the MAP petal; live updates go through the #11600 bridge; graph export arrives
through #10861; every GAP node names one of these issue numbers instead of a new issue.

## 4. Language law

All new logic is `.t27` only, with `test` or `invariant` blocks that execute. No hand edits
to `.mjs .js .ts .py .rs .sh .zig .c .yml`; foreign artifacts appear only through `t27c gen-*`
and are committed under `gen/` as L2 says. No temporary foreign probe, loader or render
script, not even in `/tmp`. What `t27c` cannot express is a compiler defect: file a minimal
`.t27` repro on #5980, record the GAP, continue with the rest. This binds DSH, every pane,
every subagent and every bee the order spawns.

## 5. Scientific boundary

Every node and every edge carries exactly one category:

| Category | Meaning | Existing label it maps to |
|---|---|---|
| Definition | A symbol given by construction (gamma := phi^-3) | spec_graph `exact`; discovery `EXACT` |
| Mathematical identity | Proven algebra, checked by a `.t27` test | spec_graph `exact` / `derived` |
| Physical observation | A measured fact with a source (three generations, PDG values) | discovery `MEASURED` |
| Hypothesis | A proposed link not yet tested | spec_graph `suggested`; discovery `SUGGESTED` |
| Prediction | A testable consequence of a hypothesis, with the test named | `suggested` + test node |
| Refutation-conflict | Evidence or a result against a node | discovery `REFUTED` |
| GAP | A missing link, tool, source or channel | spec_graph `unknown`; viz truth `UNKNOWN` |

Rules: a Mathematical identity never promotes a Hypothesis by itself. If the number of
generations is an input anywhere, the UI prints "3 is assumed, not derived" on that node and
on everything downstream of it. The chance law of `formula_discovery.t27` applies to every
numerical coincidence before it may be labelled anything above SUGGESTED. Verdicts are
`found`, `rejected` or `open`; a demo without a verdict is not a result.

## 6. Knowledge graph vocabulary

Node kinds: constant (phi, gamma), identity, field or state, symmetry, generation,
assumption, source, experiment, test, result, open question, GAP.

Edge kinds, each with a `basis` field that names a `.t27` test, a registry row, a source or a
trigit record: `defined-via`, `follows-algebraically-from`, `hypothesized`,
`supported-by-observation`, `predicts`, `contradicts`, `requires-verification`,
`produced-by` (experiment -> result), `reproduced-by` (result -> second agent's run).

Storage: the TRKG triple store of `knowledge_graph.t27`, with the edge kinds above added to
its vocabulary. Rendering: a claim-graph page state under `viz_contract.t27`. The GNN of the
MAP petal may rank candidate edges and mark them `suggested`; a GNN suggestion is never an
`exact` or `derived` edge and never changes a verdict.

## 7. Mandatory T27 OS visual

One page, four linked views, one VizState, one reducer:

1. **Model world.** State over time (for slice B: the temperature field, the steady state,
   the response to a perturbation). For slice A: the constants and the identity chain.
2. **Cause graph.** Composition, top to bottom: Mathematical definitions, then Verified
   identities (solid edges), then Proposed physical mechanism (dashed edges), then
   Generations / observations / testable predictions. A legend names solid = proven,
   dashed = hypothesized, crossed = refuted, hollow = GAP. Status is never carried by colour
   alone: every node shows its category word.
3. **Experiment map.** Explored variants against rejected variants, each with its trigit
   record id, parameters and verdict.
4. **Trust panel.** Sources, numerical error, checks passed and failed, applicability limits,
   truth level (LIVE / VERIFIED / CACHED / DEMO / UNKNOWN).

Node card: formula, category, assumptions, source or `.t27` path, dependencies, tests and
their results, limits. Experiment card: inputs, parameters, run state, output, comparison with
the acceptance criterion. An unmeasured quantity reads "not measured", never 0. Clicking a
proposed improvement must answer: better than what, under which conditions, how stable, and
confirmed by which check. Changing a premise (for example the assumed generation count)
re-marks every dependent node; the graph never silently keeps a stale verdict.

## 8. Research program

### Slice A (eight steps)

1. Recover existing materials and build the provenance map (section 3 is the start).
2. Verify the identities with our own tools: a `.t27` test for phi^2 + phi^-2 = 3 and for
   4/(1+gamma)^2 + (1+gamma)^2/4 = 3 at f64 tolerance (L5).
3. State the physical meaning of gamma as the repository holds it (Conjecture GI1,
   CONJECTURAL; Chern-Simons derivation: NO) and as the draft proposes (architecture
   parameter). Both are nodes; neither is promoted.
4. Formulate at least one candidate mechanism for the number of fermion families, or record
   GAP: no mechanism. A GAP here is a correct result.
5. Check whether 3 is derived or assumed in every candidate; mark the input nodes.
6. Internal consistency: the A5 four-generation conflict is a `contradicts` edge.
7. Extra testable consequences: every Prediction node names the test that would settle it.
8. Successes and failures live in the same graph; nothing is hidden or decorated.

### Slice B (the evolutionary physics laboratory)

Equilibrium, stability and optimality are three different checks and never one badge. The
fixed ten-step cycle of every experiment:

1. A bounded task and a measurable goal.
2. Laws, parameters, units and the domain of applicability, written in `.t27`.
3. The model and its numerical method in `.t27` (for the bench: conduction with a source,
   explicit finite differences, the stability bound on the time step stated and tested).
4. Verification against a known solution (the 1-D rod with uniform source and fixed end
   temperatures has a closed-form steady state).
5. Search for candidate states and regimes (the swarm proposes parameters; the actors run).
6. Perturb the candidates and test stability (a small perturbation must decay to the steady
   state within a stated tolerance and time).
7. Sensitivity to parameters and to numerical error (grid refinement, time-step halving).
8. Comparison with independent data (tabulated material conductivity, with its source).
9. Results and provenance saved through trigit (`beat` the record, `verdict` the outcome).
10. Independent reproduction by another agent before any node turns VERIFIED.

V&V and uncertainty quantification cannot be replaced by agent voting or by a graph that looks
right. GNN and agents propose; the physical checks decide.

**First bench.** A bounded heat-transfer and material-stability model: a given heat source,
heat removal through boundary conditions, the temperature field, the steady state, the
response to small perturbations, comparison with the known solution and with tabulated data,
and a named material limit the maximum temperature is checked against. It is NOT a real
reactor and makes no nuclear-applicability claim; its purpose is to prove the chain
`.t27 -> t27b -> experiment -> trigit -> visual` end to end. Reading for the V&V shape,
cited by the owner: JRC58112, NRC ML21160A074, the OECD-NEA multi-physics V&V workshop,
OSTI 2430250. The executor cites what it actually reads and marks the rest "not read".

## 9. Autonomous execution

- Decompose into lanes; one thread = one child issue, `Refs` this order, four-heading shape.
- Delegate to the existing executors (T27 OS panes on the free tier first, Sonnet after two
  failed attempts, Opus after four or on the owner's word; `specs/claw/model_route.t27`).
- Use a real MCP tool only where a channel exists; never claim dispatch without a real call
  and a task id. Show every missing channel in T27 OS as a GAP node.
- Verify delivery: the diff exists, the tests ran, no duplicate authors of the same node.
- Review, then continue every independent step without re-asking the owner.
- The order lifts no ban: no merging another session's PR, no deployment, no conductor or
  cron switched on, no credential change, no `$TRI` or XP claim, no foreign code.
- Every brief handed to a pane, subagent or side session starts with section 12.

## 10. Acceptance by demo in T27 OS

- The research graph opens in T27 OS and is interactive (open a node, open an experiment).
- Definitions, proven identities and hypotheses are visually distinct, with the legend.
- Every node has provenance (registry row, `.t27` path, source or trigit id) and a status.
- Computations run through our own `.t27` chain and are reproducible on a second run.
- Errors and GAPs are visible in the same graph as results.
- Changing a premise updates every dependent node.
- Only `.t27` logic was added; foreign files changed only under `gen/`.
- Every claim ends in an explicit verdict: found, rejected or open.

## 11. First deliverables and the report

1. One vertical slice for A: gamma node -> verified identity -> explicitly marked hypothetical
   transition -> candidate mechanism or GAP -> a runnable check -> the result in the live
   graph of T27 OS.
2. The first bench for B: the heat-transfer model with its four views, one verified steady
   state, one stability test, one refinement test, one reproduction by a second agent, all
   recorded through trigit.
3. A short report at `docs/physics/trinity-model-report.md`: the T27 OS surface and how to
   open it, the `.t27` sources, which checks ran and their outcomes, the actual host the
   checks ran on (never the Mac), and the remaining GAPs with their issue numbers.

## 12. Brief header for every executor (paste unchanged)

```
COST RULES (owner, 2026-10-25: work cheaper). These bind you as much as the task does.
1. Cheapest tier that can pass the gate. A free T27 OS pane (z.ai glm-4.5-flash) takes attempts 1-2; a Sonnet
   subagent takes over after 2 failed attempts; Opus after 4 or on the owner's word. Free-model output is judged
   by a machine (compiler, test), never by its own word. Law: specs/claw/model_route.t27.
2. Read only what the brief names. Find a symbol with grep, then Read with offset and limit. Never read a whole
   large spec to find one function. Never re-read a file you just edited; the tool would have failed.
3. Batch independent tool calls in one message. One round trip beats five.
4. Do not poll. A background job or a pane tells you when it ends; do not loop on its output file.
5. A subagent is for independent, bounded work, not for a lookup of a handful of tool calls. At most one
   z.ai call at a time per key: five parallel runs got 429 and 529.
6. Keep thinking off on flash models unless the task needs it (owner, 2026-10-25: thinking-off answers in
   about a quarter of the time with real content; 1305 on glm-4.7-flash is service noise, not a dead key).
7. Report in under 10 lines, as text. No recap of the task, no list of files you did not touch.
8. Stop when the gate is green. No extra refactor, no extra test, no extra doc.
9. No builds, tests or benchmarks on the Mac (hook mac-no-heavy): they run in the lab or a T27 OS pane.
10. Hard rules, always: only .t27 for code; English and ASCII on GitHub; never print, copy or commit a secret.
End your report with one line: model, tool calls, what you chose not to do.

A session merges only a PR it opened itself, and only when its brief or the owner says to; it never merges,
approves, closes, retargets or force-pushes a PR or branch that another session, bee or person opened.
Code in a T27 OS pane, not in this session. Every task declares its T27 OS target path and its visual-core
impact (layer, petal, band). New logic is .t27 only; a GAP is a minimal .t27 repro plus an issue, then continue.
```

## Boundary

- specs/physics/gamma_conjecture.t27
- specs/physics/trinity_generations.t27
- specs/physics/heat_bench.t27
- specs/graph/knowledge_graph.t27
- specs/t27f/spec_graph.t27
- specs/t27f/frontend.t27
- specs/t27f/claim_graph_viz.t27
- specs/t27os/agent_parts.t27 :: fn page_kind
- specs/t27os/glass_window.t27
- docs/physics/trinity-model-report.md
- docs/physics/EXPERIMENTS.md

## User Scenarios

- **Given** T27 OS is open on the MAP petal, **when** the operator opens the research graph,
  **then** the gamma node, the identity node and the hypothesis node are shown with distinct
  edge styles, a legend, and a category word on every node.
- **Given** a candidate mechanism takes N_generations = 3 as an input, **when** its node card
  opens, **then** the card reads "3 is assumed, not derived" and every downstream node carries
  the same mark.
- **Given** the heat bench spec with a uniform source and fixed end temperatures, **when** the
  lab actor runs it, **then** the numerical steady state matches the closed-form solution
  within the stated tolerance and the result is recorded through trigit with a verdict.
- **Given** a steady state and a small perturbation, **when** the stability test runs,
  **then** the trust panel shows the decay time, the tolerance and pass or fail as words.
- **Given** no DSH MCP channel exists, **when** the order is shown in T27 OS, **then** the
  dispatch node reads GAP with the measured reason and no task id is invented.
- **Given** a second agent reruns a recorded experiment, **when** its result matches,
  **then** the result node turns VERIFIED; **when** it differs, **then** a `contradicts` edge
  appears and the verdict stays open.

## Requirements

- FR-001: Every new piece of logic MUST be a `.t27` spec with executing `test` or `invariant`
  blocks; hand-written changes outside `.t27` and `gen/` MUST be 0 lines.
- FR-002: The claim graph MUST live in `specs/graph/knowledge_graph.t27` with the edge kinds
  of section 6; a second graph store MUST NOT be created.
- FR-003: Every node and edge MUST carry exactly one category from section 5 and a `basis`.
- FR-004: A Mathematical identity node MUST NOT raise a Hypothesis node above SUGGESTED;
  a numerical coincidence MUST pass the chance law before any label above SUGGESTED.
- FR-005: Any node whose input assumes the generation count MUST render "3 is assumed,
  not derived", and the mark MUST propagate downstream.
- FR-006: All research-graph views MUST update through `viz_apply` of `viz_contract.t27`
  and MUST show their truth level as a word, not a colour alone.
- FR-007: The heat bench MUST verify its steady state against the closed-form solution,
  MUST state and test its time-step stability bound, MUST run a perturbation test and a
  grid-refinement test, and MUST compare with a cited material datum.
- FR-008: Every experiment result MUST be recorded with trigit (`beat` and `verdict`) and
  MUST be reproduced by a second agent before it is labelled VERIFIED.
- FR-009: Every claim MUST end in a verdict word: found, rejected or open.
- FR-010: A missing surface, tool, source or channel MUST appear as a GAP node with its
  measured reason; dispatch MUST NOT be claimed without a real call and a task id.
- FR-011: Every lane MUST be its own child issue that Refs this order, and every brief MUST
  start with the section 12 header.
- FR-012: No step of this order MAY merge another session's PR, deploy, switch on a conductor
  or cron, change a credential, or claim `$TRI` or XP value.
- FR-013: The research graph MUST be one surface row in `specs/t27f/frontend.t27` with its
  status and maker measured, and its live path MUST be the #11600 bridge; a second renderer,
  bridge, loop or graph export MUST NOT be created where #11600, #12988, #10861 or #11632 own it.
- FR-014: The T27F label of every node (exact, derived, suggested, unknown) MUST pass through
  every view unchanged; no view and no GNN suggestion MAY upgrade a label.

## Success Criteria

- `git grep -l "trinity_generations" specs/physics` lists `specs/physics/trinity_generations.t27`
  and the spec's tests pass with `exit 0` on the lab host, not on the Mac.
- `specs/physics/heat_bench.t27` has at least 4 tests (steady state, stability bound,
  perturbation decay, grid refinement) and they pass with `exit 0`.
- Hand-written lines outside `.t27` and `gen/` in the PRs of this order: 0 lines.
- The research graph has 0 nodes without a category and 0 edges without a `basis`.
- Every claim node has a verdict word; 0 nodes read "proven" without an `exact` or
  `derived` edge path back to a Definition.
- `docs/physics/trinity-model-report.md` exists and names the T27 OS surface, the `.t27`
  sources, the host the checks ran on, and every remaining GAP with an issue number.
- `docs/physics/EXPERIMENTS.md` lists every bench run with its trigit record id and verdict,
  and at least 1 run is marked reproduced by a second agent.
- The dispatch node in T27 OS reads GAP until a real channel exists; 0 invented task ids.
- `git grep -n "research_graph" specs/t27f/frontend.t27` finds the new surface row, and the
  spec's own tests pass with `exit 0` on the lab; 0 new loops, bridges or graph stores appear
  beside #11600, #12988, #10861 and #11632.
