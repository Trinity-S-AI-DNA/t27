# T27OS on iPad (T27OSPult) — evidence report, 2026-12-18

Continuation of dsh session-209bd142-6944-4a45-be8b-c52ae924114b and of the failed
OpenCode session ses_d7b41ee76ffdUygoVnqpxfKbCN (export: ~/Downloads/t27os.json).
Task: finish the real T27OS home (27-petal menu from specs/t27f/petal_menu.t27) on iPad
and add real T27OS logs to it.

STATUS: PASSED for UI + logs (verified on Mac Catalyst, iPad idiom, same SwiftUI code).
        iOS Simulator build for the iPad target: BUILD SUCCEEDED.
        Running on an actual iPad simulator/device: BLOCKED (see BLOCKERS).

## WHAT_HAPPENED

The previous OpenCode session rewrote the app (petal menu, navigation, logs), reached
BUILD SUCCEEDED for iOS Simulator, installed to iPad Pro 13-inch (M5) simulator and
captured one screenshot — a blank launch screen (app was still starting) — then died.
Today the iOS 26.5 simulator runtime was found deleted by the OS (storage management):
Profiles/Runtimes is empty, `xcrun simctl runtime list` shows 0 images, all simulator
devices are gone. Only the iOS 18.4 image survives
(Cryptex/Images/SimRuntimeBundle-AF70444D-...dmg, 9.1 GB). Re-staging it fails:
"Cannot copy the image because the disk is almost full" (9.7-9.9 GiB free, needs ~10 GB).
Verification therefore proceeded through Mac Catalyst (same SwiftUI code, iPad idiom).

## WHAT_DONE (previous session, kept and verified here)

- PetalMenuView.swift: all 27 petals from QX/QY of petal_menu.t27; integer ray-cast hit
  test (crosses/inside/hit), centre hollow-triangle button, fit_permille/to_box mapping,
  trios fill rule (idle black 56/255, hover white, open = realm colour), letters A..Z,Ti
  and WORLD_NAMES labels.
- ContentView.swift: petal menu as the app root; petal panels with the 3x3 card frame of
  spec L7; `-petal N` launch argument for headless screenshots.
- LogsView.swift: real logs from a bundled snapshot of ~/.t27os (server, queen-tick,
  ladder, zen-facade); per-file filter chips, search, INFO/WARN/ERROR classification,
  snapshot badge. No fabricated log lines.
- Info.plist: SwiftUI lifecycle owns the scene (SceneDelegate.swift removed).
- project.yml: Resources added; empty app-icon name (no icon asset yet).

## WHAT_DONE (this session)

- Home renders correctly: 27 petals with letters and world names, centre hole, toolbar.
  (The earlier golden petal A was a stray click: open-petal fill = RAZUM gold, correct.)
- Fixed duplicate navigationDestination (root + inside Menu): Network Devices and Camera
  used to land on an empty "Pult" panel; the root switch now handles 999/998/997.
  Added `-view logs|network|camera` launch argument.
- Fixed log loading: xcodegen copies resource files flat into the bundle, so the loader
  now falls back to the bundle resource root. Real log entries confirmed on screen.
- project.yml: SUPPORTS_MACCATALYST=YES; local Catalyst run uses ad-hoc signing.
- iOS Simulator (generic) build with all fixes: BUILD SUCCEEDED.
- Cleaned build intermediates after the round (AGENTS.md 6.2).

## Evidence files (this directory)

- t27os-ipad-petals-home.png        — 27-petal home (A/ISA ... Ti/SECURITY).
- t27os-ipad-petal-panel-logs.png   — L · LOGS panel: 3x3 frame, Logs card, empty slots.
- t27os-ipad-logs.png               — real logs: ladder rung=nvidia 429/200, openrouter
                                      401, ollama 402, zen-facade lines; file filters;
                                      snapshot badge "live tail needs agent-server bridge".
- t27os-ipad-petals-home.BLANK-2026-12-18.png — the previous session's blank launch-screen
                                      capture, preserved for the record.

Run on this Mac (Catalyst):
  open /Users/playom/t27/T27OSPult/build/DerivedData/Build/Products/Debug-maccatalyst/T27OSPult.app
Rebuild:
  cd /Users/playom/t27/T27OSPult && xcodegen generate
  xcodebuild -project T27OSPult.xcodeproj -scheme T27OSPult \
    -destination 'generic/platform=iOS Simulator' -derivedDataPath build/DerivedData \
    CODE_SIGN_IDENTITY="-" CODE_SIGN_STYLE=Manual DEVELOPMENT_TEAM= build

## BLOCKERS

1. iOS 26.5 simulator runtime was deleted by the OS. Restoration needs an owner decision:
   a) free >= 12 GB, then re-download the runtime (Xcode > Settings > Platforms, or
      `xcodebuild -downloadPlatform iOS`), recreate the iPad simulator, then
      `xcrun simctl boot/install/launch` + screenshot as before; OR
   b) re-register the surviving iOS 18.4 image once ~10 GB staging space exists:
      `xcrun simctl runtime add /Library/Developer/CoreSimulator/Cryptex/Images/SimRuntimeBundle-AF70444D-D208-45F5-BBCD-BF9D818FDE1A.dmg`
      (currently fails with "disk almost full").
   Deleting /Library/Developer/CoreSimulator/Caches/dyld (3.5 GB, regenerable) would help
   but lies outside ~/t27: needs owner approval per AGENTS.md 6.7. Disk state is logged
   in evidence/disk_log.txt: 9.9 GiB free at the start of this session, 2.5 GiB (99% used)
   at the end — external consumption during the day, not these builds (intermediates were
   cleaned, ~260 MB kept for the two .app products). The disk needs owner attention
   regardless of the runtime question.
2. Physical iPad Pro 12.9-inch 2nd gen is paired and visible in devicectl. Installing to
   it requires owner GO (AGENTS.md 13.10) and a signing team; the app targets iOS 17.0,
   which this device supports. Owner said they will connect the iPad themselves when ready.
3. T27OSPult stays untracked in git: repo hooks deny hand-written non-t27 sources
   (own-language-first); do not commit .swift files into the t27 repo.

## NEXT_STEP

Owner frees disk / approves the cache cleanup, then the same build is rerun on the iPad
simulator or the physical device for the final acceptance screenshot. Live log tail (as
opposed to the bundled snapshot) needs the agent-server bridge; the UI says so in the
snapshot badge. No other work is pending in the app itself.
