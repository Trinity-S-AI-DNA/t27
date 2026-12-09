# Share-frame (lesson viral plate)

Owner 2026-12-09. Canonical summary lives in `SKILL.md` section **Share-frame**. Numbers stay here so agents do not invent sizes.

## Design scene

| Role | Size | Notes |
|------|------|-------|
| Default scene / feed | 1080×1350 (4:5) | Instagram / Facebook / LinkedIn / X feed |
| Square | 1080×1080 (1:1) | LinkedIn / universal |
| Stories / Reels / TikTok | 1080×1920 (9:16) | Vertical |
| Link preview `og:image` | 1200×630 (1.91:1) | JPG/PNG not WebP; keep key art in centre 630×630; ~600 KB max |

## Scale

```
scale = min(availW / sceneW, availH / sceneH)
```

Centre the scene. `availH` from HUD pane (`dvh`, `min-height: 0` chain). Z-rail and HUD outside the scene. Content height growth forbidden.

## Content budget

Title + chart + at most 3 labels + one-line takeaway. Post-scale font on 390-wide viewport >= 14px or test fails. Chart Y-axis from 0. TV/decor off in export.

## Share control

One **Share** button opens a menu. Post is the point; save is secondary.

| Action | When |
|--------|------|
| Post to X / Telegram / LinkedIn / Facebook | Always. Intent = title + page URL. https `og:image` is added to X and Telegram text only on a public page. |
| Share… | `navigator.share` present. PNG file when `canShare` allows files. |
| Copy link | Always. |
| Save PNG/JPG | Always. Same four sizes as the export table. Not WebP. |

Localhost and `127.0.0.1` cannot be fetched by a network. The menu says that, marks each post `(local link)`, and still offers copy and save.

Intent prefixes live in `lesson_shell.t27` as `SHARE_NET_X`, `SHARE_NET_TG`, `SHARE_NET_LI`, `SHARE_NET_FB`.

## Proofs

`qa/proofs/<lesson>-share-<WxH>.png` for 390×844, 768×1024, 1440×900, 1920×1080. Whole scene visible; nothing under Z-rail; no page scroll.

Batch rollout: shared shell + HUD stamp `v=shell2` covers every lesson that imports `lesson-shell.js`. Spot-prove gold `nn-relu` plus one other course; do not require a full 162-frame pass before ship.

## Build

Edit specs only. Emit `public`/`dist`. Fail build if `72vh` in dist. Preview `/health` returns build hash.
