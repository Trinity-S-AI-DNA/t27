# DSH VPS split architecture — contract, inventory, deploy plan — 2026-11-11

ORDER: DSH_VPS_SPLIT_ARCHITECTURE_V3.

## Wave 1 — architecture contract

- **Frontend/control plane:** DSH UI — local Mac at 127.0.0.1:3081 today; the
  VPS already runs a second DSH web (`node deepseek-harness/apps/cli/lib/bin.js
  web --port 3081 --no-open`, pid 8275) bound to 127.0.0.1 there.
- **Backend (agent/model workloads):** Fornex VPS 130.17.9.230.
- **Control plane:** the MCP gateway (observation-only, `t27gateway`) is the
  only agent control surface. No direct provider calls from agents.
- **Model routing:** DSH Ladder is the ONLY model entrypoint. GLM and
  OpenRouter free allowed as draft/review backends. **NVIDIA stays BLOCKED
  until `EXPOSED_KEY_REVOKED = YES`.** No paid fallback. The exposed DSH token
  is compromised and must be rotated by the owner before any external exposure.

## Wave 2 — VPS inventory (measured 01:03-01:07+07 over SSH key auth)

| Item | Value |
|---|---|
| Host | 331257.fornex.cloud, Ubuntu 24.04.4 LTS, kernel 6.8.0-147-generic, **x86_64** |
| CPU / RAM / disk | 4 cores, 7.8 GiB RAM (6.7 available), 76 GiB free on / |
| Load | idle ~94-95% |
| Docker | 29.1.3; `docker-compose` standalone present, compose plugin absent |
| Toolchain | cargo/rustc 1.99.1 at `~/.cargo/bin` |
| Already running | DSH web on 127.0.0.1:3081 (checkout `/root/deepseek-harness`, DSH 0.2.2-rc.1 merge `fcc0ad46`); postgres 5432, cloudflared, several bot services on 3000/8890/8893; sshd on 22 and 18090 |
| Staged build input | `/root/t27-build/t27-build.bundle` (64 MB, 4254 checkpoint/backup refs, predates the gateway lane) |

Resources SUFFICIENT — no stop.

## Wave 3 — release build (DONE for tri-mcp, on the VPS)

- Standalone workspace transferred to `/root/t27-gateway-build`
  (workspace shim + `cli/tri-mcp` + `gen/rust/tri/gateway_policy.rs` +
  `Cargo.lock`; 7 files, 184 KB — no secrets, no repo history transfer).
- Build: `cargo build --release -p tri-mcp` — **finished in 23.37 s**.
- Artifact: `target/release/tri-mcp`, 1018176 bytes,
  sha256 `3549f111c9fc96a9c22cc9e760f655efabe2780983302754a7003df2bb799dea`,
  target triple x86_64-unknown-linux-gnu, rustc 1.99.1.
- Smoke (stdio, with a `.trinity` stub): initialize OK; tools/list = exactly
  `gateway.status, dsh.status, cdp.observe`; non-loopback cdp.observe DENY;
  shell.run `-32601`. Same behavior as the local verified binary.
- **`tri` build deferred:** cli/tri carries workspace-internal dependencies;
  building it needs a full repo transfer. The staged bundle predates the
  gateway lane, and pushing the lane is forbidden without owner policy.
  Next bounded action (owner verdict): transfer method for the repo
  (incremental bundle from the local clone vs a push under owner policy).

## Wave 4 — DSH deploy plan (secret-free manifest)

- DSH on VPS: checkout `/root/deepseek-harness` at `fcc0ad46`
  (0.2.2-rc.1-merge); version pin recorded; update path = fetch + rebase to a
  released tag, never a dirty tree.
- Binaries: `tri-mcp` (built above, sha256 above); `tri` after repo transfer.
- Config files: profile config + `credentials.yaml` exist ON the VPS already —
  names only are recorded here; **values never leave the VPS**; rotate the
  exposed DSH token before any change that widens access.
- Ports: 3081 (DSH web, loopback), 3131 (tri/CLAW reserve), 1234 (LM Studio —
  local-only concept; on VPS use the configured free-tier routes instead),
  11434 (Ollama reserve).
- Service management: systemd unit for DSH web (`ExecStart=node .../bin.js web
  --port 3081 --no-open`, `Restart=on-failure`), same pattern for gateway.
- Reverse proxy: Caddy (a `Caddyfile.new` already staged on the VPS) with TLS +
  authentication in front of DSH; DSH stays bound to 127.0.0.1.
- Rollback: keep the previous DSH checkout one commit behind (`git checkout
  fcc0ad46 --` restores), previous bundle retained at `/root/t27-build`, and
  `plugin_manager set_bundle @local/t27-gateway-mcp enabled:false` locally
  disables the gateway; VPS services revert via systemd.

## Wave 5 — security baseline (ordered checklist for the owner/privileged run)

1. Rotate/revoke the exposed DSH token (owner, immediate).
2. NVIDIA stays disabled until `EXPOSED_KEY_REVOKED = YES`.
3. Create a non-root service user for DSH/gateway; drop root run.
4. UFW/nftables: allow 22, 80, 443 only; DSH and gateway stay on 127.0.0.1.
5. Authenticated reverse proxy (Caddy + TLS) before any external exposure.
6. fail2ban; disable SSH password authentication (key-only, already in use).
7. `docker compose` plugin install (or keep standalone) — owner's call;
   nothing installed during this order.

## Wave 6 — model routing policy (on the VPS)

- DSH Ladder = only entrypoint; GLM + OpenRouter free allowed; NVIDIA blocked
  until revocation; paid fallback forbidden; agents never call providers
  directly — every model call goes through DSH, and every agent control action
  goes through the MCP gateway (observation-only until a separate approval
  widens it).

## Wave 7 — next bounded action

Owner verdicts needed: (1) repo transfer method for the `tri` build; (2) run
the security baseline on the VPS; (3) rotate the DSH token; (4) adapter-budget
verdict carried over from V8 (a11y/screenshot increment).
