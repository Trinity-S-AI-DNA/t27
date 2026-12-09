---
name: t27os-dev-loop
description: Fast local develop-and-test loop for the T27 OS window (specs/t27os/glass_window.t27) - edit, t27b test, build, link, sign, relaunch only your own copy, screenshot, with the traps that cost time on 2026-11-16 (browser page work). Load before changing any T27 OS page, when the owner says "режим разработки", "тестирования", "ускорься", "собери и покажи", "перезапусти окно", or before building glass_window locally.
---

# T27 OS dev loop (owner, 2026-11-16: "save a skill for dev and test mode, reuse experience")

Fleet contract: load skill **`t27os-economy-work-mode`** (UNIVERSAL AGENT PROMPT V3) for
economy, evidence, retro/memory, anti-drift. Paste `work-cheap` into every brief.
This skill is the local build/test loop only.

Local only. No push, no PR, no merge unless the task allows it (check the current freeze first).

## 0. VERSION_GATE (before open/build)

LAUNCH_KIND:
- DEV_UI      -> skill t27os-dev-loop ONLY: target/t27os-local, T27OS_CHANNEL=dev, bundle ai.t27.os.dev
- PUBLISHED   -> ~/.t27os/stable or t27os-latest manifest; semver from release.t27 (today 0.2.0)
- NATIVE_LINE -> acceptance via native_version.t27 / native_accept.t27 (label 0.3.0); NOT the window header semver until wired

FORBIDDEN for DEV_UI: open /Applications/T27OS.app, ~/.t27os/stable, target/t27os/ without dev channel, open -n without checking pgrep path.

PROOF_LINE (paste in report): binary_path=… bundle_id=… CFBundleVersion=… git_HEAD=… origin/master=… STALE_UI_BASE=YES|NO

If owner says "need 0.3.0": confirm they mean native foundation line (specs) vs shipped app (still 0.2.0 in release.t27) — never claim header 0.3.0 without plist evidence.

## 1. Edit
- One product file: `specs/t27os/glass_window.t27`. ASCII only, English. Check: `grep -c '[^[:print:][:space:]]' FILE` (rc 1 = zero hits, fine).
- Page geometry lives in `pub fn` helpers (`*_rect`, `*_hit`, `*_at`) so tests and draw read the same numbers. Add a helper, never a bare literal in draw.
- When a header height or a row offset changes, every test y that clicks below it shifts by the same amount - grep the test block for the old y values (`, 17.0`, `417.0` ...) and shift them in one `sed -i ''` pass.
- JS that the feed runs (BR_FRAME_SCRIPT, BR_CTRL_SCRIPT) is a t27 string constant: `"` is `\"`, a JS `\n` is `\\n`, a regex `\x20` is `\\x20`. Edit it with exact-string Edit on the escaped text.
- `tg_read(hb, dir, file, dst)` returns the byte count and does NOT zero-terminate: read into `cap - 1` and write the 0 yourself.
- t27b refuses an untyped array literal (`unsupported construct ExprArrayLiteral ... no result type`): write `const r : [4]f64 = [4]f64 { ... };`, never `const r = [4]f64 {...}` or a literal passed straight as an argument. The test run then dies at once with rc 0 - always Read `target/test.out`, rc alone lies.
- Free tg slots: bump `TPG_N`; free tb ranges: grep `pub const TBO_` before taking one.
- Job dispatch (`browser_tick`) guards on `ACT < N`: raise N when adding an action, and extend the `*_NAMES` array.

## 2. Test (about 1.5-3 min)
Terminal tab (the Bash sandbox is fine too, but tabs show progress), new tab each run, at most 6 open - close finished ones with `stop_terminal_tab close:true`:
```
~/t27/target/release/t27b test specs/t27os/glass_window.t27 --quiet 2>&1 | tail -8 > target/test.out; echo rc=$?
```
Then Read `target/test.out`. A failing assert_eq prints left/right; plant `assert_eq(expr, 0)` to read a computed value.

## 3. Build (about 3 min), link, sign
```
~/t27/target/release/t27b build specs/t27os/glass_window.t27 -o target/t27os-local/glass_window.o --macho 2>/dev/null; echo rc=$?
```
Link + plist + sign: one Bash line (frameworks list: objc Foundation AppKit CoreGraphics CoreText CoreFoundation QuartzCore Security WebKit ImageIO; `ld -arch arm64 -platform_version macos 11.0 26.5 -syslibroot $(xcrun --show-sdk-path) -e _main -lSystem`), then `T27OS_CHANNEL=dev T27OS_BUILD=$(git rev-list --count HEAD) target/t27os-local/plist_main > .../Info.plist`, `plutil -lint`, copy `specs/t27os/icon/AppIcon.icns`, `codesign --force --sign -`.
Start the build right after a green test, in the background tab, and keep editing docs/report meanwhile.

## 4. Relaunch only your own copy
- `pgrep -fl 'MacOS/T27OS'` and kill only the pid whose path is YOUR worktree. Another session's app (e.g. DSH) is read-only: never kill it.
- `open -n --env T27OS_PAGE=B target/t27os-local/T27OS.app` (T27OS_PAGE picks the petal).
- Never build or replace t27os-pty, never repoint `~/.t27os/stable`.

## 5. Screenshot
- Two apps with bundle id `ai.t27.os.dev` look like one to computer-use (it shows the other window). Use a full-screen screenshot and find your window, or bring yours to front first.
- Save before/after, dark and light, to `target/shots/`.

## 6. Feed check (browser page)
Feed home: `~/.t27os-dev/.t27os/browser/` - `status.txt` (`<epoch> <url> <phase>`), `frame.png`, `tabs.txt`, `cur.txt`. Headless Chromium on CDP 9333. `ok` in status = live.

## 7. Report
Commit locally with `Refs #N` (L1). Report in the owner's language with the six fields, Requests out, dashboard.
