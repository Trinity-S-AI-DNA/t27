## UI Kit: 1280 px не рендерится

**Core task:** Find rendering limit in `vf_render_rgb`, save to evidence/.

### Problem
The T27F UI Kit render pipeline fails at 1280px width. Need to find the hardcoded limit.

### Investigation
1. **Search for limits** in visual factory code:
   - `vf_render_rgb` function
   - Buffer size constants
   - Texture/framebuffer allocations
   - Shader uniform limits

2. **Check specifications** in PR #23 for:
   - Max render size declarations
   - Size variant definitions (100+ variants mentioned)
   - Color scheme constraints

3. **Test incremental sizes** to find exact boundary:
   - 1279px vs 1280px
   - Check if it's power-of-2 related (1024, 2048)
   - Check if it's GPU memory related

### Files to examine
- Visual factory render implementation
- Shader code
- Buffer allocation logic
- Size variant tables

### Deliverables
- Root cause identified (file, line, constant)
- Fix proposed and tested
- Evidence saved to `evidence/ui-kit-render-limit/`
- Updated specs if limit is intentional

### Acceptance criteria
- Exact limit location found
- 1280px renders correctly after fix
- Evidence documented with before/after
- No regression at other sizes

**Milestone:** M0 — Lab foundation (UI Kit track)