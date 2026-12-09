---
name: lesson-shell
description: "Upgrade or ship a t27.ai course lesson inside the HUD: Triptych | Lesson | Spec tabs as .t27 widgets, phi constructor, fit-no-scroll, Spec-family Lesson card, no decorative hairlines. Load for lesson tab, lesson-shell, triptych parts A/B/C, nn-relu pattern, course lesson polish, УРОК/ТРИПТИХ/СПЕКА, improve other lessons like relu. Gold sample: specs/widgets/nn-relu.t27 + specs/theme/lesson_shell.t27 (gHashTag/trinity)."
license: MIT
metadata:
  type: reference
  version: "1.0"
  baseline_date: "2026-12-09"
  author: gHashTag (Dmitrii Vasilev)
  updated: "2026-12-09"
  gold_widget: nn-relu
---

# lesson-shell -- course lessons as composable .t27 widgets

Owner lock-in 2026-12-09: **nn-relu looks good -- copy the pattern, do not reinvent chrome.**
Every tab is widgets from `.t27`. Shell law is shared; lesson content is per-widget.
Use this skill to economically bring **other** lessons up to the same bar.

Fleet contract: skill **`t27os-economy-work-mode`** (V3) + paste `work-cheap` on every brief.
Screenshot / T27L / no silent scope expansion apply here too.

## Read first (SSOT -- do not duplicate numbers here)

| Role | Path (trinity `apps/website/`) |
|------|--------------------------------|
| Shell law (tabs, phi, gaps, lesson card CSS, motion, reduced-motion) | `specs/theme/lesson_shell.t27` |
| Runtime | `public/widgets/lesson-shell.js` + generated `lesson-shell.css` |
| Gold lesson | `specs/widgets/nn-relu.t27` + `public/widgets/nn-relu/` |
| Contract checklist (required consts) | `specs/theme/lesson_widget_contract.t27` |
| Play / Spec Cmp UI | `public/play/player.t27` (`FIRST_TAB=compile`) |
| HUD host (FROZEN -- compose only) | `specs/site/landing_ru.t27` + skill `hud-shell-frozen` |
| Course recipe (27 lessons) | skill `course-27` |
| Gallery / doctor | skill `widget-forge` |
| T27F / TVF motion epic | t27 `#14267`; skill `t27f`; writer `#14270` |

Stub / checklist copy for agents: `references/lesson-widget-stub.md` in this skill directory.
Detailed traps: `references/traps.md`.

## Cheap workflow (one lesson)

1. **Copy gold, do not invent a second shell.** Open `nn-relu.t27`. New or upgraded lesson = same `SAY_*` / `K_*` shape + own numbers/words/art.
2. **Fill the contract** in `lesson_widget_contract.t27` (required keys). Missing `SAY_PLAY_SPEC` or parts = incomplete.
3. **Triptych = spare parts A/B/C** (`SAY_TRIPTYCH_PARTS`), not one cropped blob. Dark plate: `K_TRIPTYCH_DARK = true`. Optional `SAY_TRIPTYCH_WASM` when TVF clip exists.
4. **Lesson tab** draws inside `.ls-lesson-card` (shell injects Spec-family type/spacing). No new hairline borders. Use fluid `clamp` hierarchy already in `CSS_LESSON_CARD`; do not pack sections slitno.
5. **Spec tab** = `/play/embed.html` over `SAY_PLAY_SPEC`; default embed tab **compile** (loading Cmp animation), not code.
6. **Generate / sync:** `node scripts/widget-pages-from-spec.mjs` (or project equivalent); sync `dist` / `public/widgets` + bump landing `?v=` stamp. **Do not hand-edit** generated `lesson-shell.css` -- change the `.t27` and emit.
7. **Prove yourself:** screenshot Triptych / Lesson / Spec at ~1100, ~768 (or square), ~390. Read the images. Fail if side wasteland, scroll inside triptych, white decorative lines, or overlapping lesson prose/chart.
8. **HUD frozen.** Never restructure landing XYZ rails for lesson polish.
9. **No push/deploy** without owner GO.

## Layout law (summary -- values live in lesson_shell.t27)

- **Tabs:** Triptych | Lesson | Spec. Default open = Triptych when parts exist.
- **Desk / square / landscape:** horizontal row of three 1:1 cells; fill useful width; `GAP_PX = 8`.
- **Phone stack:** only when `width <= NARROW (640)` AND `height/width >= PORTRAIT_MIN (1.25)`.
- **Fit-no-scroll:** cell = min(width budget, height budget); embed `.ls` fills pane height.
- **No decorative white borders** on shell / cubes / lesson-card / play frame.
- **Motion:** prefers-reduced-motion first; else SVG beats NEGATIVE -> THRESHOLD -> POSITIVE; TVF WASM when present.
- **Lesson type:** title / body / label / value / meta via `clamp` + space ladder 4/8/12/16/24. Chart and note must not overlap.

## Do / Don't

| Do | Don't |
|----|--------|
| Extend `lesson_shell.t27` for shared chrome | Glue Spec/Lesson chrome into `landing_ru` |
| Reuse nn-relu PARTS + SAY_PLAY_SPEC pattern | One opaque JPG cropped differently per breakpoint |
| Self-screenshot and Read | Claim responsive without proof |
| RU words in `i18n/widgets.ru.json` | Cyrillic in ASCII `.t27` shell |

## Related

- `course-27` -- plan/split a full 27-lesson course
- `widget-forge` -- gallery doctor / export (tools); course lessons still use widget-pages-from-spec
- `canon-image-style` -- white paper engraving plates (lesson HUD prefers **dark-native** plates)
- `t27f` / `t27f-triptych-loop` -- visual / before-after; in-lesson TVF is `#14267`
