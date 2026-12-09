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

- Owner 2026-12-09: the former right-rail actions (GitHub, Telegram, X, spec, counters, EN) **live in the header** (`.hudmeta`). Do not restore `<nav class="side">` for them. Commit `83efe4fe8` duplicated them; that restore was wrong.
- The header main menu (`.top .rail`, Courses … Map) and the left course list stay. Never shrink the rail so the chips eat it.
- **NEVER truncate** the left course list; **NEVER** move `.chat` onto the left rail (`grid-area:2/1`)
- Chat is the floating face (`.chat-float`) plus a compact fixed glass card: `right:16px`, `border-radius:16px`, not flush 0. Not a right-rail tile.
- CHAT DESIGN FROZEN 2026-12-09 — do not restyle composer/host card without owner; white btn + black petal logo; oval form; right:16px; no ЗАКРЫТЬ; no .side. Skill `course-chat`.
- FACE LOCK 2026-12-10 — portrait stays `ghashtag-avatar.jpg`. Human **144022504** `@t27_dev`. Bot **8527452024** `@t27ai_bot` is not the face. Desk float 75px, phone 62px.
- Chat face stays the approved `ghashtag-avatar.jpg` (`CHAT_AVATAR`). Already approved. Do not replace it. Super-admin human is Telegram 144022504 (@t27_dev). Bot @t27ai_bot is 8527452024 (not a human, not super-admin). The face is the owner continuation. Voice: `specs/automation/owner_voice_reel.t27` (Qwen3-TTS 1.7B clone). Full table in skill `course-chat`.
- **NEVER remove or hide** courses for mobile — overflow/scroll only
- New features = separate components, not landing HTML surgery
- Before editing trinity landing HUD: diff course-count vs `origin/main`; refuse if count drops

Do not invent a second HUD law here — follow the trinity skill.
