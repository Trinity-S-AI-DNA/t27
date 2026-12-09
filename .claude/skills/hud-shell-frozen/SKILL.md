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

- Owner GO 2026-12-09: former right-menu actions live in the header (`.hudmeta`); chat is the floating face (`.chat-float`, `avDrift`) with no side chrome. Left courses (all N) and bottom Z stay. Do not rebuild the square `.side` column.
- **NEVER truncate** the left course list; **NEVER** move `.chat` onto the left rail (`grid-area:2/1`)
- Open chat is the drawer at `grid-area:2/3/3/4`. Not a FAB sheet over Ask/Send.
- **NEVER remove or hide** courses for mobile — overflow/scroll only
- New features = separate components, not landing HTML surgery
- Before editing trinity landing HUD: diff course-count vs `origin/main`; refuse if count drops

Do not invent a second HUD law here — follow the trinity skill.
