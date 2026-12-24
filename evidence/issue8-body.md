## Ladder: `openrouter` и `ollama` отказывают

**Core task:** Diagnose 2 failing ladder rungs, revoke old Z.ai keys.

### Current state
- Ladder health endpoint: `curl -s http://127.0.0.1:3131/health`
- 2 rungs failing: openrouter and ollama
- VPS (prod): 6 ZAI_KEYs active in `/opt/good-time-agency/.env`
- Need to revoke old keys

### Diagnosis steps
1. **Check ladder logs** for specific error codes
2. **Test each rung manually**:
   - `openrouter`: check API key validity, rate limits, model availability
   - `ollama`: check local service status, model availability, endpoint
3. **Revoke old Z.ai keys** on VPS (rotate credentials)
4. **Update ladder config** with new keys
5. **Test all rungs** after rotation

### Acceptance criteria
- All ladder rungs return healthy status
- Old Z.ai keys revoked
- New keys configured and tested
- Ladder health shows all green

**Milestone:** M0 — Lab foundation