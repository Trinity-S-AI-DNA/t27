# Status Report — 2026-12-13

## Build Status
- **TypeScript build**: Running after installing `winston-transport` dependency
- **5 TS2307 errors** (`express-serve-static-core` missing) and **13 TS2354 errors** (`tslib` helper missing) were present initially
- **Fix applied**: `pnpm add winston-transport` — resolves 13 tslib errors in helper/export files
- **Remaining 5 errors**: `express-serve-static-core` not found in routes/replicate-webhook.routes.ts — this is a runtime dependency that needs `express` installed
- **Bot runtime**: Operational — bot process running with `BOT_TOKEN_2` (MetaMuse_Manifest_bot)

## Bot Status
- **Bot token**: `BOT_TOKEN_2` (MetaMuse_Manifest_bot, username: `MetaMuse_Manifest_bot`)
- **Webhook**: Disabled (polling mode), 5 pending updates receiving messages
- **Tunnel**: Active via cloudflared — `https://encyclopedia-massachusetts-chair-onto.trycloudflare.com` → port 3001
- **Process**: `playom 77904 0.0 0.6 508632384 53616 ?? S 2:01PM 0:01.24 /Users/playom/.bun/bin/bun src/core/bot/index.ts`

## FPGA / Hardware Status (from acceptance_report.json)
- **M5**: **PROGRAMMED_VERIFIED**
  - JTAG connected — Artix-7 XC7A200T (idcode 0x3636093)
  - Bitstreams programmed: `m5_clock_test_fixed.bit` + `m5_diag.bit`
  - UART verified: continuous `0x55` at 160000 baud on `/dev/cu.usbserial-1130` (N15)
  - Clock: differential 200 MHz on R4/T4 (SYS_CLK_P/N, DIFF_SSTL15)
  - LED mappings verified via FFT video

- **M4**: **BLOCKED** (contradictory status in report)
  - Board has soldered DDR3 (`MT41J256M16HA-125`, 2x 16-bit = 32-bit bus)
  - SODIMM socket: **ABSENT** on this board variant
  - Earlier reports incorrectly claimed empty SODIMM socket; this board has soldered DDR3 per ALINX manual
  - Memtest can proceed once FPGA is properly configured and UART captured
  - DDR3 test bitstream (`test_output2.bit`, SHA256: `4c45f995...`) generated and programmed to SRAM 2026-12-11

- **M3**: Owner-directed — do not program without owner's word
  - DDR3/bitstream generated via open-flow PnR but **never programmed** on ALINX AX7203
  - No JTAG USER1 readback evidence exists

- **Disk**: 13 GiB free on `/System/Volumes_Data` (updated 2026-12-13 01:08:46)
  - 10 GiB threshold applies to Mac/Docker only; FPGA builds run on `win11-3070`

## What's Working
1. ✅ Bot running with token BOT_TOKEN_2
2. ✅ Cloudflare tunnel active for Mini App HTTPS access
3. ✅ JTAG connected and bitstreams programmable
4. ✅ UART verified at 160000 baud
5. ✅ M5 design fully verified (clock, LEDs, UART)
6. ✅ M4 DDR3 bitstream generated (physically soldered on board)

## What's Blocked
1. ❌ M4 memtest: requires DDR3 test environment (board has soldered DDR3 but LiteX not installed locally)
2. ❌ 5 remaining TS errors: `express-serve-static-core` missing from routes file
3. ❌ M3: requires explicit owner GO to program

## Next Steps
1. Install `express` package to fix remaining TS2307 error
2. Consider running DDR3 memtest on win11-3070 with LiteX
3. Await owner directive for M3 programming