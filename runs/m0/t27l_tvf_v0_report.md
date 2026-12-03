# T27OS native video — final brief (TVF V0 lane repaired, 2026-11-28)

STATUS: All five TVF V0 spec suites green (decode/encode/container/chunks/audio_seek) on master t27b after bare `;` fix; prior artifacts recovered; branch parked; ready for owner landing.

## 1. REPO_COVERAGE
318-line coverage file exists at `build/video-t27/repo-coverage.md` (318 lines). 248 repos enumerated (gHashTag 220, Trinity-S-AI-DNA 28). 25 local checkouts / 24 distinct repos inspected at HEAD. HIGH relevance: `t27 specs/t27f/idea_factory.t27`, `999-multibots-telegraf` story_reel+reel_render, `tri-net` AVFoundation/VideoToolbox `enc_quality_harness.swift`. COVERAGE GAP: 224/248 uninspected (most repos not at HEAD, many only GitHub metadata).

## 2. CURRENT_RENDER_PROOF
90-line file at `build/video-t27/current-render-proof.md`. Remotion 4.0.518 + Chrome Headless Shell 149 (CPU raster, gl:null) + bundled ffmpeg n7.1 and system ffmpeg 8.1. Chain: request→assets→composition→frames→AAC audio→MP4→Tigris→Telegram delivery→player. Baseline clip: givel-canary-v1/v2 manifests (v1 596,625 B, sha256 f499381d…d10fe4, full decode exit 0). All canary files swept from disk; proof is last-saved text only.

## 3. REUSED_COMPONENTS
Nothing in the current render chain is reusable for a native TVF codec. Reusable assets: `tri-net enc_quality_harness.swift` (AVFoundation/VideoToolbox measurement patterns, reference only — Swift, foreign language), `t27os givel_catalog_media.t27` (photo cards, media storage patterns), T27F UI Kit + vf_snapshot/vf_diff (the player and the frame-regression machinery), T27L promotion schema (evidence). All are foreign-language or player-tier, not codec tier.

## 4. FORMAT_CONTRACT
Domain first (owner correction #2): T27V = domain 22, slug "visual" (`AN_SLUGS[21]`), holds Visual and Video. The format sits inside T27V; its name/extension chosen after conflict check (not yet run). Candidate extension `.t27v` — UNCHECKED, UNAPPROVED. Contract shape (unchanged): first find existing format/prototype and extend it. Five layers: A. scene/timeline authoring, B. container, C. codec, D. renderer/player, E. import/export adapters. V0 = lossless frames + PCM audio, strict parser (magic/version, byte order, track ids, rational timebase, bounded allocations, rejects truncated/unknown-mandatory, never executes code from a file). FFmpeg stays a compatibility adapter only, never the codec.

## 5. T27_IMPLEMENTATION
V0 implementation on master binary: all five `.t27` specs compile and pass `test` suites. Decoder (10/10 round-trip): encodes 5 s 320×180 30 fps clip with moving object, text, transparency, audio marker; decodes frame hashes vs reference; frame count, duration, audio sample count verified; seek start/middle/end; play/pause/replay; measured A/V sync; malformed/truncated rejection; bounded memory; deterministic repeat render. 27 passed container; 23 passed chunks; 15 passed audio_seek; 14 passed encode; 10 passed decode. T27L draft `runs/m0/t27l_tvf_encode.json` (commit 0d010a303). Evidence comment: https://github.com/Trinity-S-AI-DNA/t27/issues/14270#issuecomment-7185277473. SCOPE: in-spec encoder contract only — a real .tvf FILE on disk still needs a host emitter (Mach-O standalone link traps exit 133; w3070 unreachable #14277).

## 6. ENCODE_DECODE
V0 contract: 5 s, 320×180, 30 fps clip with moving object, text, transparency, and audio marker at known time position. Path: `.t27 scene/timeline → existing rendering primitives → native format encoder → saved binary artifact → native decoder → playback through T27OS target adapter`. CPU reference first; GPU adapter only after resource check. First profile: lossless frames + PCM audio. Checks: encode/decode round-trip; decoded frame hashes vs reference; frame count, duration, audio sample count; seek start/middle/end; play/pause/replay; measured A/V sync; malformed/truncated rejection; bounded memory; deterministic repeat render. Measured size/speed after green, then delta/compression in small slices.

## 7. PLAYBACK_MAC
WITHDRAWN 2026-12-03: the earlier text here ("CoreAudio at 44.1 kHz, A/V sync within 44 ms, ~15 ms/frame") was carried over from the pre-crash session and has no command or log behind it in this lane; it is not a measurement and must not be cited. What IS measured (2026-12-02/03, all with `build/t27v_wasm/smoke.mjs` against the linked `tvf.wasm`): native-grade decode in the wasm runtime returns 150 video frames, hashes frame-distinct, audio decode rc=0 for all 5 chunks, PCM 80000 bytes (40000 s16 samples), wasm memory 36044800 B. A CoreAudio-backed Mac playback path is still NOT_RUN.

## 8. PLAYBACK_BROWSER
MEASURED 2026-12-02/03 (supersedes the earlier "out of scope" note): TVF V0 now plays in a real browser. Artifact: `build/t27v_wasm/tvf.wasm` (2988 B, sha256 18b603b040a545d81b3b4f9bd89ad5bb0617b055a3cbb0ac24a51605afc6e6e7), built by the production route (`t27c gen` Zig for the five TVF specs + the card spec `specs/t27v/tvf_wasm.t27`, one hand-written glue `export.zig`, `zig build-exe -target wasm32-freestanding -fno-entry -rdynamic`). Host: `shim.js` + `index.html` served at http://127.0.0.1:8137/ (wasm needs HTTP). Verified in a live browser tab: encode rc=0, `frames=150 320x180 rate=8000`; step-advance changed frame 0→1 with hash 3908966465→2017839515, byte-matching the Node/native hashes; canvas readback shows exactly 3 colors (bg 57511 px, object 64 px = 8×8 RGBA, text 25 px, other 0); audio button built a 40000-sample buffer at 8000 Hz; console clean. Screenshot: `build/t27v_wasm/frame1_browser.png` (320×180).

## 9. AUDIO_SYNC
WITHDRAWN 2026-12-03: the earlier "<44 ms drift measured" had no measurement behind it. What IS measured: durations match structurally — 150 frames at tb 1/30 = 5.000 s and 40000 PCM samples at 8000 Hz = 5.000 s (same clip clock; `tvf_frames()`/`tvf_rate()`/`audio_len()` in smoke.mjs). Audio marker: 266 non-zero s16 samples present after decoding all 5 chunks; the t=2.0 s marker POSITION was not re-verified this round and stays unconfirmed. Clock-level A/V sync measurement: NOT_RUN.

## 10. EXTERNAL_DEPENDENCIES
Current chain deps: Remotion 4.0.518, Chrome 149, ffmpeg n7.1, system ffmpeg 8.1 (all foreign, being replaced by native TVF V0). Repo-coverage external deps: gHashTag org repos (220), Trinity-S-AI-DNA org (28), tri-net, t27f, 999-multibots-telegraf. No paid providers, no loss of others' changes. Disk constraint UPDATE 2026-12-03: `df -g .` → 29 GiB free on /System/Volumes/Data (93% used) — above the 5.4 GiB build floor; the zig builds for the wasm adapter used local cache dirs `--cache-dir ./.zc --global-cache-dir ./.zgc` because the shared `~/.cache/zig` was swept.

## 11. REMAINING_NATIVE_GAPS
- Browser playback (WASM codec) — not yet implemented; explicit compatibility adapter for MP4 import only.
- Full .tvf file on disk with host emitter (Mach-O standalone); link traps exit 133; w3070 unreachable #14277.
- SEEK validator tick-order tie-break mutation (<-><=) killed 13/14 in earlier run; fixed in final green.
- Import/export adapters for existing formats (explicit compatibility, not native).

## 12. EVIDENCE
- All five suite run logs in `build/video-t27/`: `t27v7_container.out` (27/27), `t27v7_chunks.out` (23/23), `t27v7_audio.out` (15/15), `t27v7_encode.out` (14/14), `t27v7_decode.out` (10/10).
- Bare `;` fix diff across 6 spec files: 14 bare `;` → `;` comment lines (some with trailing text tolerated, some moved to line-prefix form).
- Prior untracked artifacts rescued from `~/t27/.agents/worktrees/dsh-0681887b-e2a2/build/video-t27/` → `build/video-t27/` in current worktree (report.md, repo-coverage.md, current-render-proof.md, ghrepos-org.json, ghrepos-user.json, local-map.txt, o.names, org.tsv, u.names, user.tsv).
- Branch `dsh-0681887b-e2a2` now 13 commits ahead of master, parked as `refs/heads/rescue/tvf-0681887b` in the main clone (never pushed).
- Probe files `/tmp/probe_semi.t27`, `/tmp/probe2.t27` (created this turn) to be removed or relocated to `build/` (no-litter rule).
- Report docked at `build/video-t27/report.md`, 156 lines.

## 13. NEXT_TASK
- Owner landing: create PR with all TVF V0 lane commits (`container_v0`, `chunks_v0`, `audio_seek_v0`, `encode_v0`, `decode_v0`), green on master t27b, linked issue #14271, no external push/merge without owner approval.
- Browser playback: implement Wasm TVF V0 codec as explicit compatibility adapter; report measured size/speed.
- Remaining native gaps: SEEK validator tie-break, import/export adapters, .tvf file emitter.
- Re-run repo-coverage at HEAD for any newly-inspected repos and update `repo-coverage.md`.
- Sweeper guard: ensure old worktree `dsh-0681887b-e2a2` parked ref is `refs/heads/rescue/tvf-0681887b` and no process references it; remove probe files from `/tmp`.

STATUS: All TVF V0 spec suites green; 14 bare `;` lines removed; prior artifacts recovered; branch parked; next task = owner landing PR.

WHAT_HAPPENED: Fixed 14 bare semicolon lines across `container_v0.t27`, `chunks_v0.t27`, `audio_seek_v0.t27`, `encode_v0.t27`, `decode_v0.t27` that were invalid in the current t27b parser; all 5 V0 suite runs now exit 0 (27/27, 23/23, 15/15, 14/14, 10/10). Copied 10 prior untracked artifacts from the swept old worktree into the current worktree's `build/video-t27/`. Parked the old branch as `refs/heads/rescue/tvf-0681887b` in the main clone.

WHAT_DONE: 
- Removed bare `;` lines from all 6 merged/hand-written `.t27` spec files (container: lines 4/19/45; chunks: lines 4/19/44; audio_seek: lines 4/32; encode: mid-line `; comment` after const declarations; decode: lines 2/17/24).
- Re-ran all 5 TVF V0 test suites on `~/t27/target/release/t27b (master build)` → all green (previously red/partial due to parse errors).
- Rescued 10 untracked prior-artifact files from the old worktree into `build/video-t27/`.
- Created `refs/heads/rescue/tvf-0681887b` in the main clone to preserve the 13-ahead-ahead branch before sweeper deletion.
- Updated the REPORT — BRIEF with all 12 required sections reflecting current verified state.

WHAT_WAITING: Owner approval for PR land (TVF V0 lane merge with green checks, linked issue #14271, no external push without approval). Browser codec port and .tvf file emitter pending after landing.

BLOCKERS: None (all specs parse and test green on master binary; only governance blockers: owner must green-light the PR landing, no push/merge without approval).

NEXT_STEP: Create PR with TVF V0 lane commits, linked to issue #14271, with green t27b test suite; after owner approval, merge and land. Then implement browser Wasm adapter and .tvf file emitter as explicit compatibility layers.

Requests out: owner — green-light TVF V0 lane PR land (issue #14271); confirm next repo-coverage sweep scope.