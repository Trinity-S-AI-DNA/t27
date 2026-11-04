---
id: t27os-layout-contract
name: T27OS Layout Contract
description: The Yoga-style layout contract for T27OS chat UI. Use when placing the QUEEN CHAT composer, dock, buttons, input, or native DSH clipping, so draw, hit-test and native frames never drift apart.
---

# T27OS Layout Contract

The law is `specs/t27os/chat_layout.t27`. One tree, one `resolve_layout` pass; draw, hit-test and the
native DSH clip all read the same rects.

## Rules

- Never use independent absolute coordinates for primary UI.
- Resolve layout once; draw and hit-test from the same resolved rects.
- Buttons belong to the composer header, not the dock.
- The dock contains the dock header + transcript only; never `...`, `x`, input or Send.
- Native overlays (the DSH clip) must consume the resolved rects, never a second coordinate source.
- Add a structural invariant for every new region; a visual screenshot is not a substitute for layout
  assertions.
- The composer rows stack header -> status -> input; the header is Spacer + More + Close, right-aligned.

## Anti-patterns

```text
draw_button(x = composer_right - 48)      -- forbidden: hand-computed
hit_test(x >= composer_right - 56)        -- forbidden: drifts from draw
input_rect = (16, ..., 1200, ...)         -- forbidden: magic numbers
```

## Allowed

```text
draw_button(layout.composer.close)
hit_test(layout.composer.close)
input_rect = layout.composer.input
```

## Verify

- `t27b test specs/t27os/chat_layout.t27` must pass every invariant.
- `t27b test specs/t27os/glass_window.t27` must pass after any rect change.
- A change that moves a rect without a matching invariant is incomplete.
