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

- Classic 4-sided HUD: left courses (all N) + right `.side` square tiles + bottom Z + top Y — **keep all four**
- **NEVER delete** right `.side` tiles (ЧАТ/GitHub/Telegram/X/СПЕКА/counters); header-only rewrite was refused by owner 2026-12-09
- Zero-g chat is `@keyframes avDrift` on the side chat avatar only; click opens `#chatbox`. Do not replace `.side` with `.hudmeta` or `.chat-float`
- **NEVER truncate** the left course list; **NEVER** move `.chat` onto the left rail (`grid-area:2/1`)
- **NEVER remove or hide** courses for mobile — overflow/scroll only
- New features = separate components, not landing HTML surgery
- Before editing trinity landing HUD: diff course-count vs `origin/main`; refuse if count drops

Do not invent a second HUD law here — follow the trinity skill.
