---
name: lesson-shell
description: "Upgrade or ship a t27.ai course lesson inside the HUD: Triptych | Lesson | Spec tabs as .t27 widgets, phi constructor, fit-no-scroll, Spec-family Lesson card, share social + save, Spec autoplay. Load for lesson tab, lesson-shell, triptych parts A/B/C, nn-relu pattern, course lesson polish, УРОК/ТРИПТИХ/СПЕКА, batch apply to all lessons. Gold sample: specs/widgets/nn-relu.t27 + specs/theme/lesson_shell.t27 (gHashTag/trinity)."
license: MIT
metadata:
  type: reference
  version: "1.3"
  baseline_date: "2026-12-09"
  author: gHashTag (Dmitrii Vasilev)
  updated: "2026-12-09"
  gold_widget: nn-relu
  shell_stamp: shell2
---

# lesson-shell -- course lessons as composable .t27 widgets

Owner lock-in 2026-12-09: **nn-relu looks good -- copy the pattern, do not reinvent chrome.**
Every tab is widgets from `.t27`. Shell law is shared; lesson content is per-widget.
Use this skill to economically bring **other** lessons up to the same bar.

Owner correction 2026-12-09 (viral share): Lesson is a **share-frame scene**, not content that grows until it slides under the HUD Z-rail. Spec already fits the pane; Lesson must fit a fixed-aspect **scene** that scales as one plate so a social screenshot on any phone/desk shows the whole lesson in one area.

Owner 2026-12-09 (batch): **Apply the shared shell to all course lessons in one pass.** Do not drip-feed one lesson when the law lives in `lesson_shell.t27` + `lesson-shell.js`. Stamp HUD embeds `v=shell2` (or later) together.

Owner 2026-12-09 (chat): **CHAT DESIGN FROZEN 2026-12-09 — do not restyle composer/host card without owner; white btn + black petal logo; oval form; right:16px; no ЗАКРЫТЬ; no .side.** Load skill `course-chat` before any chat chrome edit. Lessons use this shared shell; they do not invent a second chat skin.

Owner 2026-12-10 (living assistant): the floating face stays the approved `ghashtag-avatar.jpg`. The lesson posts `course-avatar-lipsync` once, for `welcome.mp4` (the full owner-voice line). Tab changes do not restart it. A clip plays only if that file exists and is his voice (`owner_voice_reel.t27`). Human **144022504** `@t27_dev`. Bot **8527452024** `@t27ai_bot` is not the face. Reduced motion keeps the still. Diameter: desk 75px, phone 62px.

Fleet contract: skill **`t27os-economy-work-mode`** (V3) + paste `work-cheap` on every brief.
Screenshot / T27L / no silent scope expansion apply here too.

## Read first (SSOT -- do not duplicate numbers here)

| Role | Path (trinity `apps/website/`) |
|------|--------------------------------|
| Shell law (tabs, phi, gaps, lesson card CSS, motion, share, Spec autoplay) | `specs/theme/lesson_shell.t27` |
| Runtime | `public/widgets/lesson-shell.js` + generated `lesson-shell.css` |
| Gold lesson | `specs/widgets/nn-relu.t27` + `public/widgets/nn-relu/` |
| Contract checklist (required consts) | `specs/theme/lesson_widget_contract.t27` |
| Play / Spec Cmp UI | `public/play/player.t27` (`FIRST_TAB=compile`, `AUTOPLAY_PARAMS`) |
| HUD host (compose only; header holds former right-rail links) | `specs/site/landing_ru.t27` + skill `hud-shell-frozen` |
| Course recipe (27 lessons) | skill `course-27` |
| Gallery / doctor | skill `widget-forge` |
| T27F / TVF motion epic | t27 `#14267`; skill `t27f`; writer `#14270` |

Stub / checklist copy for agents: `references/lesson-widget-stub.md` in this skill directory.
Detailed traps: `references/traps.md`.
Share sizes / social menu: `references/share-frame.md`.

## Batch apply (all lessons) -- preferred path

Shared chrome is one emit. Course lessons that already import `lesson-shell` pick it up together.

1. Edit law only in `specs/theme/lesson_shell.t27` (and `lesson-shell.js` when behaviour needs code).
2. Emit shell: `node scripts/widget-pages-from-spec.mjs --shell-only` (writes `public/widgets/lesson-shell.css`).
3. Refresh tool pages that import the shell (import-map hash): `node scripts/widget-pages-from-spec.mjs` (full). Or limit to course prefixes when the script supports filters.
4. Stamp every course-lesson embed in `landing_ru.t27` `LZ_HREFS` to the same cache bust (`v=shell2`). Update matching asserts (`shell1` -> `shell2`). Keep non-lesson gallery tools (`bit-autopsy`, FPGA probes, bare `vc-*` without shell) without forcing Triptych|Lesson|Spec chrome.
5. Sync `public/widgets/lesson-shell.*` into `dist/widgets/`; bump `BUILD.json` hash via preview emit or copy. Regenerate `public/{ru,en}/index.html` from the landing spec (CI `emit-widget-pages` / pinned `t27c gen-text` when Mac `t27c` is blocked).
6. Prove on **two** courses at minimum (gold `nn-relu` + one basics or golden): Triptych / Lesson / Spec, Share menu, Spec autoplay without Play click. Spot-check a third course.

**Course families on the shell today (~162 widgets):** `basics-*`, `nn-*`, `golden-*`, `hive-*`, `tc-*`, and DSP lesson widgets that already import `lesson-shell.js`. Not every `/widgets/` URL in `LZ_HREFS` is a lesson-shell surface.

## Cheap workflow (one new lesson)

1. **Copy gold, do not invent a second shell.** Open `nn-relu.t27`. New or upgraded lesson = same `SAY_*` / `K_*` shape + own numbers/words/art.
2. **Fill the contract** in `lesson_widget_contract.t27` (required keys). Missing `SAY_PLAY_SPEC` or parts = incomplete.
3. **Triptych = spare parts A/B/C** (`SAY_TRIPTYCH_PARTS`), not one cropped blob. Dark plate: `K_TRIPTYCH_DARK = true`. Optional `SAY_TRIPTYCH_WASM` when TVF clip exists.
4. **Lesson tab** draws inside `.ls-lesson-card` (shell injects Spec-family type/spacing). No new hairline borders. Use fluid `clamp` hierarchy already in `CSS_LESSON_CARD`; do not pack sections slitno. Runtime mounts share-frame (`.ls-stage` / Share menu) via `mountShareFrame`.
5. **Spec tab** = `/play/embed.html` over `SAY_PLAY_SPEC`; default embed tab **compile**, not code. **No outer breadcrumb** (`.ls-spec-head`) between the tab strip and the play iframe — the tab already says Spec; path/title live inside play only (owner 2026-12-09). Opening Spec **autoplays** the compile timeline (stages, syntax tree, backend bars) via `?autoplay=1` (`SPEC_EMBED_AUTOPLAY`). The Spec panel is opaque immediately — no veil, no fade of `.ls-play`. Play and Replay stay; a return to the tab clicks Replay (`data-k="again"`). `prefers-reduced-motion` shows the final frame immediately. The 12s ink clock stays on Lesson and Triptych only.
6. **Generate / sync:** `node scripts/widget-pages-from-spec.mjs`; sync `dist` / `public/widgets` + bump landing `?v=shellN` stamp for that lesson (or batch all). **Do not hand-edit** generated `lesson-shell.css` -- change the `.t27` and emit.
7. **Prove yourself:** screenshot Triptych / Lesson / Spec at ~1100, ~768 (or square), ~390. Read the images. Fail if side wasteland, scroll inside triptych, white decorative lines, or overlapping lesson prose/chart.
8. **HUD:** skill `hud-shell-frozen` and skill `course-chat` — former right-rail links live in header `.hudmeta`; floating glass chat (`right:16px`, radius 16); white send button and black petal mark; do not restore `<nav class="side">` for those links. Never restructure landing XYZ rails for lesson polish.
9. **No push/deploy** without owner GO.

## Layout law (summary -- values live in lesson_shell.t27)

- **Tabs:** Triptych | Lesson | Spec, plus **Clip** only when the lesson sets both `SAY_TUTORIAL_VIDEO_16X9` and `SAY_TUTORIAL_VIDEO_9X16`. English label `Clip` (`SAY_TAB_TUTORIAL`); RU label in `i18n/widgets.ru.json` (`Клип`). There is no `widgets.en.json`; English is the spec string. Gold `nn-relu` ships `/media/lesson-film/nn-relu/tutorial-16x9` and `tutorial-9x16` (webm, mp4 twin, poster). Chapters are Triptych then Lesson then Spec, once in 16:9 and once in 9:16. The shell picks from the viewport (9:16 on a tall phone) and the bar still offers both. Opening the tab autoplays; reduced motion shows the poster and does not play. Other lessons stay three tabs until a later batch. Do not render 162 films in one pass.
- **Desk / square / landscape:** horizontal row of three 1:1 cells; fill useful width; `GAP_PX = 8`.
- **Phone stack:** only when `width <= NARROW (640)` AND `height/width >= PORTRAIT_MIN (1.25)`.
- **Fit-no-scroll:** cell = min(width budget, height budget); embed `.ls` fills pane height.
- **No decorative white borders** on shell / cubes / lesson-card / play frame.
- **Motion:** `prefers-reduced-motion` first — static final frame, no draw. Lesson and Triptych: one 12s ink clock, one shot, then hold (`pathLength` / `stroke-dashoffset`). Lesson chart: `CSS_LESSON_MOTION` / `.ls-intro`. Triptych TV: `tv.svg` on that clock, transparent on black. While a later plate crosses an earlier drawing, dim that underlayer by opacity into the black (about 0.18) until the lead settles. No gray card, no lightened wash, no gleam sweep. Spec: no panel fade; the player compile timeline autoplays when the tab is shown. No glow, no bounce, no outer `.ls-spec-head`. TV / share decor **off by default** in Lesson export.
- **Lesson type:** title / body / label / value / meta via `clamp` + space ladder 4/8/12/16/24. Chart and note must not overlap.

## Share-frame (owner 2026-12-09) -- viral screenshot law

Root cause of "Lesson under Z-rail": Lesson grew by content; Spec already fits pane height. Do **not** only shrink chart to Spec scale -- give Lesson a **fixed scene** and scale the whole plate.

1. **Scene format (default):** design size **1080×1350 (4:5)** for feed posts. Content MUST fit with **no scroll**; content-driven height growth is forbidden.
2. **Scale:** `scale = min(availW/1080, availH/1350)`, center the scene. `availH` comes from the HUD pane (`100dvh` chain, `min-height: 0` on every grid/flex level). Z-rail and HUD chrome stay **outside** the scene.
3. **Content budget:** title + chart + at most 3 labels + one-line takeaway. After scale, font size on a 390-wide viewport must stay **>= 14px** or the test fails.
4. **Share button:** one control opens a menu. Share means **post to a network**, plus copy, plus optional save. It does not only download a file.
   - **Post to** X, Telegram, LinkedIn, Facebook. Intent URL carries the lesson title and the page URL. When the page is a public https URL and `og:image` is https, X and Telegram also get that image URL. LinkedIn and Facebook take the page URL (their crawler reads `og:image`).
   - **Share…** when `navigator.share` exists. Attach the 1080×1350 PNG when `canShare({ files })` allows; otherwise share title + URL.
   - **Copy link.**
   - **Save PNG/JPG** stays, secondary, same sizes (not WebP):
     - 1080×1350 (4:5 feed -- Instagram / Facebook / LinkedIn / X)
     - 1080×1080 (1:1)
     - 1080×1920 (9:16 Stories / Reels / TikTok)
     - 1200×630 (1.91:1 `og:image`, keep key message inside centre 630×630, file **< ~600 KB**)
   - **Localhost / 127.0.0.1:** networks cannot load the page. The menu says so, labels each post as a local link, and still offers copy + save.
   No HUD chrome in export; optional watermark / lesson URL. TV effect and decor off in export. Chart shows **Y from 0** with readable labels.
5. **og:image** per lesson: 1200×630 absolute HTTPS URL + title/description.
6. **Autotest:** viewports 390×844, 768×1024, 1440×900, 1920×1080 -- whole scene visible, chart above Z-rail, no page scroll; save `qa/proofs/<lesson>-share-<WxH>.png`.
7. **Rollout:** **batch** via shared shell + one HUD stamp (`shell2`). Spot-prove gold + one other course; do not require 162 manual screenshot passes before ship.
8. **Build hygiene:** edit specs only; `public`/`dist` are build emits; build **fails** if `72vh` appears in dist; preview `/health` returns build hash so agents stop guessing which tree `:8934` serves.

Virality is not guaranteed by format alone: one strong takeaway, clear title, lesson link/QR in frame, author credit. Prefer three export variants for the first lesson and let the owner pick.

## Do / Don't

| Do | Don't |
|----|--------|
| Extend `lesson_shell.t27` for shared chrome | Glue Spec/Lesson chrome into `landing_ru` |
| Batch-stamp course embeds (`v=shellN`) | Leave nn on `lessonlock1` / `svg4b` while basics on `shell1` |
| Build Lesson as a fixed share-frame scene | Let Lesson grow by content under the Z-rail |
| Reuse nn-relu PARTS + SAY_PLAY_SPEC pattern | One opaque JPG cropped differently per breakpoint |
| Spec autoplay on tab show | Soft-fade the Spec panel instead of the compile timeline |
| Self-screenshot gold + one more course | Claim all 162 proven without a shared emit |
| RU words in `i18n/widgets.ru.json` | Cyrillic in ASCII `.t27` shell |
| Edit specs → emit public/dist | Hand-edit dist while preview serves another tree |

## Related

- `hud-shell-frozen` -- HUD header / float chat (`right:16px`, radius 16) / no right-rail restore for moved links
- `course-chat` -- frozen composer and host card (white button, black petal mark, oval form)
- `course-27` -- plan/split a full 27-lesson course
- `widget-forge` -- gallery doctor / export (tools); course lessons still use widget-pages-from-spec
- `canon-image-style` -- white paper engraving plates (lesson HUD prefers **dark-native** plates)
- `t27f` / `t27f-triptych-loop` -- visual / before-after; in-lesson TVF is `#14267`
