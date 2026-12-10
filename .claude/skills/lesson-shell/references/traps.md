# lesson-shell traps (paid for 2026-12-09)

- **HUD is host only.** Spec/Lesson/Triptych chrome in `landing_ru` was wrong; belongs in `lesson_shell.t27`. Skill `hud-shell-frozen`: do not truncate or restructure XYZ rails.
- **Default tab is Triptych**, not Spec. Spec *content* defaults to **compile/Cmp** inside the player (`SAY_PLAY_EMBED_TAB` / `FIRST_TAB=compile`). Owner rejected "open Spec tab by default".
- **Wrong Spec screen** = code tab or missing embed. Fix `SAY_PLAY_SPEC` + dist specs sync + player first tab; do not swap shell default tab.
- **One plate blob crops badly.** Use `SAY_TRIPTYCH_PARTS` A/B/C square SVGs; plate is sr-only. `K_TRIPTYCH_DARK` avoids invert on dark HUD.
- **Skinny center column** = phone stack or undersized cell. Square/landscape must stay horizontal desk row; fill useful width; `GAP_PX=8`.
- **White hairlines** owner rejected after Spec-harmony pass. Borders on `.ls-lesson-card` / cubes / `.ls-play` = 0.
- **Lesson slitno** = no type hierarchy / overlapping note on chart. Use `CSS_LESSON_CARD` clamps + space ladder; note below chart with margin.
- **Importmap / dist stale** = Triptych or Spec 404. Sync widgets + `t27/files/specs`; bump `?v=`.
- **Hand-edit `lesson-shell.css`** = drifts from SSOT. Edit `.t27`, regenerate.
- **TVF missing** = SVG beat fallback OK; wire `SAY_TRIPTYCH_WASM` only when artifact exists (#14267).
- **canon-image-style** white plates are for paper figures; course HUD lessons prefer dark-native engravings.
- **RU strings** in `i18n/widgets.ru.json`; shell `.t27` stays ASCII.
