#!/usr/bin/env python3

import serial
import time
import sys
from datetime import datetime

def monitor_uart(port='/dev/cu.usbserial-1130', baudrate=160000, timeout=60):
    """
    Monitor UART for 0x55 heartbeat from FPGA.
    
    M5 design is expected to send 0x55 byte continuously at 160k baud:
    - 200MHz clock
    - 160k baud rate 
    - DIV = 1250 (200,000,000 / 160,000 = 1250)
    - Heartbeat period = 10 cycles (HB_CYCLES) 
    - Expected heartbeat rate = 200MHz / 1250 / 10 = 16kHz
    """
    print(f"Monitoring {port} at {baudrate} baud for 0x55 heartbeat")
    print(f"Expected pattern: 0x55 (start bit + 8 data bits LSB-first + stop bit)")
    print(f"Timeout: {timeout} seconds")
    print("="*60)
    
    try:
        ser = serial.Serial(port, baudrate, timeout=1)
        print(f"Serial port opened successfully")
        print(f"Device: {ser.name}")
        print(f"Baud rate: {ser.baudrate}")
        print(f"Timeout: {ser.timeout}s")
        print("="*60)
        
        start_time = time.time()
        last_byte_time = start_time
        heartbeat_count = 0
        non_heartbeat_count = 0
        buffer = []
        
        while (time.time() - start_time) < timeout:
            if ser.in_waiting:
                data = ser.read(ser.in_waiting)
                current_time = time.time()
                
                for byte in data:
                    buffer.append((byte, current_time - start_time))
                    last_byte_time = current_time
                    
                    if byte == 0x55:
                        heartbeat_count += 1
                        elapsed = current_time - start_time
                        print(f"✓ HEARTBEAT: 0x55 (count: {heartbeat_count}, elapsed: {elapsed:.2f}s)")
                    else:
                        non_heartbeat_count += 1
                        if non_heartbeat_count <= 10:  # Show first 10 non-heartbeats
                            print(f"  Other: 0x{byte:02X}")
                        elif non_heartbeat_count == 11:
                            print("  (suppressing further non-heartbeat output)")
            
            # Check for timeout condition (no data for 5+ seconds)
            if (time.time() - last_byte_time) > 5 and buffer:
                print(f"\n⚠ No data for 5 seconds... waiting...")
                time.sleep(1)
        
        # Final statistics
        total_runtime = time.time() - start_time
        total_bytes_received = heartbeat_count + non_heartbeat_count
        
        print("\n" + "="*60)
        print("MONITORING COMPLETE")
        print("="*60)
        print(f"Total runtime: {total_runtime:.2f} seconds")
        print(f"Total bytes received: {total_bytes_received}")
        print(f"Heartbeat bytes (0x55): {heartbeat_count}")
        print(f"Other bytes: {non_heartbeat_count}")
        
        if heartbeat_count > 0:
            print(f"\n✅ SUCCESS: FPGA heartbeat detected! {heartbeat_count} x 0x55 bytes received.")
            return True
        else:
            print(f"\n❌ FAILURE: No heartbeat detected. No 0x55 bytes received.")
            print(f"Hardware verification FAILED - FPGA not responding as expected.")
            return False
            
    except serial.SerialException as e:
        print(f"❌ Serial error: {e}")
        print(f"Ensure CP2102N driver is installed and device {port} exists")
        return False
    except Exception as e:
        print(f"❌ Unexpected error: {e}")
        return False
    finally:
        try:
            ser.close()
            print("Serial port closed")
        except:
            pass

if __name__ == "__main__":
    # Get port from command line if provided
    port = sys.argv[1] if len(sys.argv) > 1 else '/dev/cu.usbserial-1130'
    
    print("M5 FPGA UART Heartbeat Monitor")
    print(f"Design: m5_enhanced.v (ALINX AX7203)")
    print(f"Target: 0x55 heartbeat at 160k baud")
    print(f"Device: {port}")
    print("="*60)
    
    success = monitor_uart(port)
    sys.exit(0 if success else 1)