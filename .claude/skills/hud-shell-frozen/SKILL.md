---
name: hud-shell-frozen
description: >-
  Pointer skill: trinity landing HUD must not be truncated or redesigned.
  Use when agents touch trinity apps/website landing_ru, HUD rails, or course
  menus from a t27 lane. Canonical skill lives in gHashTag/trinity.
---

# HUD shell FROZEN (pointer)

Canonical skill + rule live in **trinity**:

- Skill: `trinity/.claude/skills/hud-shell-frozen/SKILL.md`
- Rule: `trinity/.cursor/rules/hud-shell-frozen.mdc`
- Spec banner: `trinity/apps/website/specs/site/landing_ru.t27` (`FROZEN HUD SHELL`)

## Non-negotiables

- Classic **4-sided** HUD: top nav, **left courses (all N)**, **right ЧАТ + social**, bottom Z — never invent a new layout
- **NEVER truncate** courses / rails; **NEVER** move ЧАТ off the right `.side`
- **NEVER remove or hide** courses for mobile — overflow/scroll only
- New features = separate components, not landing HTML surgery
- Before editing trinity landing HUD: diff course-count vs `origin/main`; refuse if count drops

Do not invent a second HUD law here — follow the trinity skill.
