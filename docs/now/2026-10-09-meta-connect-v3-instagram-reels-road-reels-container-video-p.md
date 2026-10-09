# NOW -- meta-connect v3: Instagram reels road (REELS container, video polling, measured limits) (2026-10-09)

## meta-connect v3: Instagram reels road (REELS container, video polling, measured limits) (Closes #8150)

- Reels road: media_type REELS with video_url and share_to_feed; video wins over image
- Video container polled once a minute for at most five minutes (Meta docs, 2026-10-09)
- Measured reel limits, caption limit reused, MaybePosted unchanged, a video still needs the owner's yes
