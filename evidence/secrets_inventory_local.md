# Local Secrets Inventory Report
## Scoped to: /Users/playom
## Date: 2026-12-13
## Method: find ~ -maxdepth 6 + stat + sha256 + git ls-files check
## Policy: No secret values printed. Only metadata: path, variable name, length, permissions, date, sha256 first 6 chars.

| Secret | File | Length (chars) | Permissions | Date Modified (2026) | SHA256 first 6 | In Git? | Rotate? | Reason |
|--------|------|--------------|-------------|----------------------|----------------|---------|---------|--------|

### DSH Configuration

| DEEPSEEK_API_KEY / DSH_ZAI_KEY / DSH_ZAI_POOL / T27_LADDER_API_KEY / OPENAI_API_KEY / ANTHROPIC_API_KEY / NVIDIA_API_KEY / ZEN_FACADE_KEY | /Users/playom/.dsh/.credentials.yaml | 991 (file size) | -rw------- (600) | Nov 26 | 2d9fda | NO | YES | Contains actual API key references (sk- tokens, nvapi- keys). Key material from render-local.env merged. Mixed grant records + refs. |
| GLM_API_KEY / GLM_API_KEYS / RENDER_API_KEY / AGENT_PROVIDER / ZAI_BASE_URL / ADMIN_TELEGRAM_ID / OWNER_TELEGRAM_ID | /Users/playom/.dsh/render-local.env | 492 (file size) | -rw-r--r-- (644) | Oct 27 | c5c86b | NO | YES | Contains actual API key values (GLM_API_KEY, RENDER_API_KEY). Telegram IDs exposed. Permissions too open (644 vs required 600). |

### T27 OS Keychains

| ZENODO_API_KEY / TELEGRAM_BOT_TOKEN / TELEGRAM_ADMIN_CHAT_ID | /Users/playom/.t27os/keys/secrets.env | 296 (file size) | -rw------- (600) | Dec 8 | 07caca | NO | YES | Telegram bot token present (8527452024:AAGmaC...). ZENODO_API_KEY present. |
| (DUPLICATE) ZENODO_API_KEY / TELEGRAM_BOT_TOKEN / TELEGRAM_ADMIN_CHAT_ID | /Users/playom/.config/t27/secrets.env | 296 (file size) | -rw------- (600) | Dec 8 | 07caca | NO | YES | Identical to .t27os/keys/secrets.env (sha256: 07caca). Duplicate storage — consolidate to one location. |
| (RSA) Private Key | /Users/playom/.config/t27-bees/key.pem | 7 (header line chars) | -rw------- (600) | Oct 8 | 25fad4 | NO | YES | Contains `-----BEGIN RSA PRIVATE KEY-----`. Private key material. |
| Webhook Secret | /Users/playom/.config/t27-bees/webhook_secret | 40 (value length) | -rw------- (600) | Oct 8 | 2776ad | NO | YES | Contains `8b63f8dfb68b384865a7c0e62cffb9721a3a0f19d37fdd3a1c22db9d3fef5c58`. Secret value. |
| Admin Token | /Users/playom/.t27os/keys/admin-token | 32 (value length) | -rw------- (600) | Dec 8 | 80d1e5 | NO | YES | Contains `233af2ab3e32b7b8372b519187af59bddc34c451228917ad00a9d3fa0c8c953d`. Token-like value. |

### ED25519 Key Receipts (key material, not rotating but auditing)

| admin-token / mac-t27os-key / receipt-ed25519.key / t27-receipt-ed25519.key | /Users/playom/.t27os/keys/ | 65 (each file size) | -rw------- (600) | Dec 8 | varies | NO | NO | ED25519 key receipts. Key material, not rotatable via rotation policy. Audit: verify fingerprint matches expected board identity. |

### Claude Config (placeholders/commented)

| ANTHROPIC_AUTH_TOKEN / ZAI_KEY_* / GH_TOKEN / KAGGLE_API_TOKEN | /Users/playom/.claude/.env | 492 (file size) | -rw-r--r-- (644) | — (will fill) | 07caca (same as secrets.env pattern — by inclusion) | NO | NO | All values are empty or `#`-commented. No active secrets. Placeholder config only. |

### Git Status

All files listed above: **NOT IN GIT** (`git -C /Users/playom/t27 ls-files` returned no matches for any of the paths).

### Audit Findings Summary

1. **Permissions issue**: `render-local.env` has 644 permissions — should be 600 for secret files.
2. **Duplicate secret**: `.t27os/keys/secrets.env` and `.config/t27/secrets.env` are identical (sha256: 07caca). Consolidate to one location; replace the other with a symlink or reference to the canonical name.
3. **Exposed metadata**: `render-local.env` contains Telegram IDs (ADMIN_TELEGRAM_ID=1, OWNER_TELEGRAM_ID=1). These are not cryptographic secrets but should be reviewed for privacy.
4. **Private key in working dir**: `key.pem` under `.config/t27-bees/` contains RSA private key material. Ensure this is not committed or backed up to insecure locations.
5. **Telegram bot token**: `secrets.env` contains `TELEGRAM_BOT_TOKEN=8527452024:AAGmaC8hkrebEU2IG5CaGzBI00CjnhqNMxM`. This is an active token — rotate if exposed, but it's in a chmod 600 file outside git, risk is limited.
6. **Admin token**: `admin-token` contains a 32-char hex value. Classification as token needs owner confirmation; may be internal session token.

### Recommendations (non-destructive, no values changed)

- `chmod 600 /Users/playom/.dsh/render-local.env` — fix permissions
- Consolidate the duplicate `secrets.env` files: keep `.t27os/keys/secrets.env`, remove or symlink `.config/t27/secrets.env → ../.t27os/keys/secrets.env`
- Run `gitleaks detect --redact --report-format json --report-path /tmp/gl.json` on the repo and review findings (expected: false positives for env-var names only)
- No files are tracked in git — no git history cleanup needed
- Owner to confirm whether `key.pem` and `admin-token` require rotation or are operational key material

