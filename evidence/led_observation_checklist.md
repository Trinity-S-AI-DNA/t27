# LED Observation Checklist — AX7203 Board

**Date**: 2026-12-17
**Objective**: Verify bitstream loaded and logic running (NOT just JTAG transfer)

## Board: ALINX AX7203 (xc7a200tfbg484-2)

### LED Layout (active LOW)
- **LED0 (B13)**: Reset monitor
  - If RESET button **NOT pressed**: LED0 = ON (pull-up active)
  - If RESET button **pressed**: LED0 = OFF
- **LED1 (C13)**: Clock/heartbeat
  - **Should blink ~3 Hz** (200M / 2^26 = ~2.98 Hz)
  - Blink proves 200 MHz clock is running
- **LED2 (D14)**: Constant ON test
  - **Should be solid ON** (output LOW = LED ON)
  - OFF = bitstream not loaded or pin polarity wrong
- **LED3 (D15)**: Constant OFF test
  - **Should be solid OFF** (output HIGH = LED OFF)
  - ON = bitstream not loaded or pin polarity wrong

## Observation Protocol

1. **Clear environment**: Ensure no serial port is open (screen, cu, python3 serial)
2. **Observe LEDs** for 5-10 seconds
3. **Record**: Which LEDs are ON/OFF and blinking status

## Expected Behavior for m5_diag_rebuild.bit

| LED | State | Meaning |
|-----|-------|---------|
| LED0 (B13) | **ON** (solid) | Reset NOT pressed (rst_n = 1) |
| LED1 (C13) | **Blinking** (~3 Hz) | 200 MHz clock running |
| LED2 (D14) | **ON** (solid) | Pin wired correctly, output LOW |
| LED3 (D15) | **OFF** (solid) | Pin wired correctly, output HIGH |

## If LED2 is OFF

- Bitstream **not programmed correctly**
- Retry: `sudo openFPGALoader -c digilent_hs2 /Users/playom/t27/build/fpga/m5_diag_rebuild.bit`
- Verify checksum: `shasum -a 256 /Users/playom/t27/build/fpga/m5_diag_rebuild.bit`

## If LED2 is ON but UART silent

- Proceed to: Check pin mapping, verify CP2102N wiring, test 9600 baud fallback

## No Camera Available

- Use iPhone/Android camera to photograph board
- Or use CLI: `ffmpeg -f avfoundation -list_devices true -i ""` to verify camera name
- Logitech Brio 100 should appear as "HD-камера FaceTime" or similar

## Documentation

After observation, run:
```bash
echo "LED0=$(grep 'LED0' <<< 'observed')" >> /Users/playom/t27/evidence/led_observation_2026-12-17.txt
echo "LED1=$(grep 'LED1' <<< 'observed')" >> /Users/playom/t27/evidence/led_observation_2026-12-17.txt
echo "LED2=$(grep 'LED2' <<< 'observed')" >> /Users/playom/t27/evidence/led_observation_2026-12-17.txt
echo "LED3=$(grep 'LED3' <<< 'observed')" >> /Users/playom/t27/evidence/led_observation_2026-12-17.txt
```
