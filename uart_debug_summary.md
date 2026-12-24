# UART Heartbeat Verification Status - M5 DDR3 P&R Pipeline

## Current Status (2026-12-06)

### Problem
- M5 bitstream (m5_new.bit, SHA256 b38754d5) successfully loaded via JTAG
- Design now running on ALINX AX7203 (XC7A200T)
- Expected heartbeat: 0x55 byte sent at 160 kbaud via UART on pin N15
- Need to verify both:
  1. UART output on /dev/cu.usbserial-1130 
  2. LED B13 (led_d5) blinking at ~1Hz (active low)

### USB UART Issue Analysis
**CP2102N USB-to-UART Bridge Controller** detected but **NOT creating serial device**

#### Physical Connection
- Device: Silicon Labs CP2102N USB to UART Bridge Controller
- Vendor ID: 4292, Product ID: 60000  
- Serial Number: f29b9f74a016f01192063aadb887153e
- Location: USB Address 2, Port 1
- Detected in ioreg as active device

#### Apple System Configuration
- macOS 26.3.1 (Sonoma)
- AppleUSBCDC kext (5.0.0) loaded
- AppleUSBACM kext (5.0.0) loaded
- No Silabs VCP driver installed (download blocked)

#### Diagnostic Findings
1. **Device Properties**:
   - bDeviceClass: 0 (vendor-specific)
   - bDeviceSubClass: 0 (vendor-specific)
   - bDeviceProtocol: 0 (vendor-specific)
   - No interface information available in ioreg

2. **Driver Analysis**:
   - AppleUSBCDC has "CDCCompositeDevice Vendor" entry for bDeviceClass=0, bDeviceProtocol=0
   - AppleUSBACM expects bInterfaceClass=2 (CDC-ACM) but CP2102N uses vendor-specific interface
   - No Silabs VCP driver available (download blocked, CDN unavailable)

3. **Driver Load Attempts**:
   - AppleUSBCDC already active (kextstat shows it loaded)
   - AppleUSBACM manually loaded (shows loaded in kextstat)
   - No new serial device nodes created

#### Root Cause
The CP2102N presents itself as a **vendor-specific device (Class 0)** with a proprietary interface, not as a standard CDC-ACM device (Class 2). Apple's built-in drivers only handle:
- CDC-ACM devices (Class 2, Subclass 2, Protocol 0/1)
- Generic CDC composite devices

The CP2102N's proprietary interface requires the **Silabs VCP driver** which is not available on this system.

#### Available Workarounds
1. **Alternative CP2102N Driver Source**:
   - GitHub releases blocked (404 error)
   - Silabs CDN blocked (403 error)
   - No third-party driver available

2. **Alternative Hardware**:
   - Use different USB-to-UART adapter with Apple-compatible drivers
   - Use FTDI-based adapter (CH34x drivers working)

3. **System Extension**:
   - Install Silabs VCP driver via System Extensions when available

### Current Status
- **BLOCKED**: Cannot verify UART heartbeat due to missing driver
- **NEXT STEP**: Find alternative CP2102N driver source or use alternative hardware
- **LED Verification**: Still possible to check LED B13 blinking on AX7203

### M5 Pipeline Impact
- JTAG programming: ✅ COMPLETE
- UART verification: ❌ BLOCKED (driver issue)
- Design validation: 🔶 PENDING (LED verification possible)
- Milestone status: PROGRAMMED_CHIPDB_UNVERIFIED

### Files Referenced
- `m5_new.bit` - Current bitstream (SHA256 b38754d5)
- `jtag_m5_new.log` - JTAG programming successful
- `m5_enhanced.v` - Design source with 0x55 heartbeat
- `/dev/cu.usbserial-1130` - Target UART device (NOT CREATED)