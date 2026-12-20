---
name: t27-vision
description: "T27OS visual self-investigation: window capture, CDP screenshots, before/after diff, VPS vision verdict, RESULT.json evidence"
---

# t27-vision — T27OS visual self-investigation

## Purpose
Capture real T27OS windows (running in Terminal.app or as T27OS.app), compare before/after screenshots pixel-wise, optionally route a screenshot to a vision model on a VPS, and emit a verifiable `RESULT.json` evidence contract. Implements the Screenshot Law and Visual Regression Law from `UNIVERSAL_AGENT_PROMPT_V3` for T27OS agents.

## When to use
- Visual verification of T27OS panes, desktop app windows, or browser pages before/after a change.
- Evidence required for a merge: screenshot on disk, diff computed, `RESULT.json` written.
- Do NOT use when only code/text changed with no UI surface.

## Always-on rules

1. **Local edits are pre-approved; only pushes need GO.** Fixing a script, patching a skill file, copying a skill into a skills directory, or building/rerunning locally are never gated on a question. Only `git push` (or publish/merge/deploy/credential changes) to an external repo requires the owner's explicit "GO push" naming the commit or files.

2. **Do not ask before doing local work.** When the user has already ordered a fix, execute it and report the result. Asking "want me to do X?" for work they already requested is a workflow error. Ask only when the choice changes the outcome or the action is irreversible/external.

3. **SKILL.md front matter must match the loader.** When creating or installing a skill, keep front matter to `name` and `description` only — Hermes rejects extra front-matter keys (`version`, `platforms`, `tags`) with "not supported on this platform" — and quote the description when it contains a colon (an unquoted colon breaks YAML parsing). An existing skill that already loads with those extra keys is valid: don't strip or recreate it; check `skill_view(name='<skill>')` and `readiness_status == available`.

4. **Rely on the tool's own output, not your recitation.** Report the exact numbers/strings the command printed; if a recap differs from tool output, the tool is authoritative. Don't paraphrase counts (e.g. 1172 vs 935) — quote what the tool returned.

5. **Before/after screenshots require a real visual change.** Scrolling or clicking something that doesn't move the page produces no-op frames. Take a change that visibly alters the window (open a dropdown, click a toggle, resize), then diff. A no-op pair diff = identical pixels; a menu-open pair diff = hundreds of thousands of pixels. A 0-pixel diff is a no-op, not a pass — never cite identical captures or a 0-pixel `diff.json` as a visual regression pass.

6. **screenshot-capture.py: T27OS runs in Terminal.app or as T27OS.app, not as a browser page.** The script must: (a) accept an app-name filter as argv[1], (b) keep only `kCGWindowLayer == 0` (screen layer), (c) sort by area descending and pick the largest match. Try `process "T27OS"` first; if no window is found, fall back to Terminal.app windows running `t27os-pty`. Without a filter it picks the Dock/Fullscreen Backdrop. Report the actual window owner (e.g. "Terminal") — do not claim `owner: T27OS` unless the window is owned by T27OS itself.

7. **Reproduce the diff against the tool output.** After running `screenshot-diff.py`, quote its JSON verbatim. Don't recompute or round numbers in prose.

8. **Skill loading is per-platform.** `skill_view` failing with "Skill not found" or "not supported on this platform" means the skill is not loaded in that agent's active skill set — disk presence is not loading. Check each agent (OpenCode, Claude Code, Hermes) separately; a skill can load in one and not another.

9. **VPS vision model is a separate task.** The skill handles capture + pixel-diff only. Reading image content via a VPS vision model (endpoint from config, key never printed) is a distinct task, not solved by this skill. Don't claim the "agent cannot see screenshots (503)" problem is fixed by capture/diff alone.

10. **Do not change alpha/text-color constants to fix a layer-visibility bug.** If hexagonal agent cards show through an open panel, the cause is a drawing-order/visibility problem in the drawing code: the card-drawing call runs while a dashboard/panel is open. Changing AGENTS_LINE_ALPHA or THV_AGENTS_LINE_ALPHA alters text opacity only and leaves the card layer untouched. Guard the card-drawing call itself (for example gate it on pane/dashboard state being inactive) and verify with pixel diff, not by tweaking constants.

11. **`git reset --hard` can destroy uncommitted work.** If a reset moves HEAD past commits that carried real spec edits, restore with `git revert` for each contributing commit (they stay in history and in the public branch) or `git diff old HEAD -- file` and re-apply. Never `reset --hard` as cleanup when uncommitted spec edits are in play.

12. **Screenshot scripts belong in the skill, not only the repo.** `scripts/screenshot-capture.py` (window-owner filter, layer 0, largest area, T27OS.app then Terminal fallback) and `scripts/screenshot-diff.py` (region diff, JSON verdict) are static support files — invoke them rather than hand-typing AppleScript each time. Keep the skill's rules aligned with what the scripts actually do.

## Capture methods

### 1. Desktop window capture (macOS, preferred)
Window bounds come from `CGWindowListCopyWindowInfo` (Quartz) — **never AppleScript**.
Capture: `screencapture -R <x>,<y>,<w>,<h> -o <out.png>`.
Script: `scripts/screenshot-capture.py [<app-name>] <out.png>` — lists windows via Quartz, filters by app name, writes a region PNG.

### 2. Browser capture (CDP)
Use `browser_exec` headless Chromium → `Page.captureScreenshot` → PNG bytes → write file.
Loopback-only for T27OS fixtures; external only with owner GO.
A script that only prints paths or asserts images are identical is not capture/diff verification — the repo's `scripts/verify-browser-cdp.py` is such a stub; drive `browser_exec` and diff real captures.

## Diff
`scripts/screenshot-diff.py <before.png> <after.png> [--region x,y,w,h] [--threshold N]`
- Computes changed-pixel count and changed-region bbox; writes `diff.json`.
- Exit code 0 if diff ≤ threshold, 1 otherwise.

## Vision model on VPS
Endpoint from config (env `T27_VISION_ENDPOINT`); key never printed or committed. Sends PNG base64, returns verdict text, appended to `RESULT.json` as `vision_verdict`.

## Evidence contract: RESULT.json
```json
{
  "task": "<task-id>",
  "spec": {"path": "<rel-path>", "sha256": "<hex>"},
  "before": {"path": "<rel-path>", "sha256": "<hex>"},
  "after": {"path": "<rel-path>", "sha256": "<hex>"},
  "diff": {"pixels": N, "region": [x,y,w,h], "threshold": N, "pass": bool},
  "verdict": "PASS|FAIL|BLOCKED",
  "loopback_only": true,
  "timestamp_utc": "<ISO8601>"
}
```

## Prohibitions
- Never write "verified"/"PASSED"/"PROVEN" unless `RESULT.json` exists with `verdict: PASS` and both screenshots are on disk.
- No `/Users/…` absolute paths in committed files.
- No secret values; env-var names only.
- No hand-written layout or manual pixel coordinates outside the capture script.

## File layout (skill folder = this SKILL.md only)
Repo `t27-vision/` carries `SKILL.md`, `scripts/`, `README.md`, `LICENSE`. `evidence/` is gitignored.

## Layering and verification pitfalls

- If a previous agent made constant tweaks, diff the spec against the pre-change commit before assuming the symptom is fixed.
- A spec diff that shows only the intended guard line is the minimum evidence; a diff against a stale commit may omit sidebar fixes that live in older commits.
