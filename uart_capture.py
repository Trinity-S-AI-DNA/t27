#!/usr/bin/env python3

import serial
import time
import sys
from collections import deque

def auto_detect_baud(port, baud_rates):
    """Try different baud rates to find the right one"""
    for baud in baud_rates:
        try:
            ser = serial.Serial(port, baud, timeout=1)
            ser.rts = False
            ser.dtr = False
            
            print(f"Testing {baud} baud...")
            
            # Wait for data
            start_time = time.time()
            data = []
            
            while time.time() - start_time < 3:  # 3 second test
                if ser.in_waiting > 0:
                    byte = ser.read(1)
                    data.append(byte)
                    print(f"  Received: 0x{byte[0]:02x}")
                    break
                
                time.sleep(0.1)
            
            ser.close()
            
            if data:
                print(f"  Found data at {baud} baud!")
                return baud, data
            
        except Exception as e:
            print(f"  Error at {baud}: {e}")
            continue
    
    return None, []

def main():
    port = '/dev/cu.usbserial-1130'
    
    # Common baud rates to test
    baud_rates = [
        9600, 19200, 38400, 57600, 115200, 230400, 460800,
        921600, 1000000, 1500000, 2000000,
        160000  # The specific baud rate we expect
    ]
    
    print("Auto-detecting UART baud rate...")
    print("-" * 50)
    
    baud, data = auto_detect_baud(port, baud_rates)
    
    if baud:
        print(f"\nSuccess! Found data at {baud} baud.")
        print(f"Data received: {data.hex()}")
        
        # Now monitor at the detected baud rate
        print(f"\nMonitoring at {baud} baud...")
        monitor_uart(port, baud)
    else:
        print("\nNo data found at any tested baud rate.")
        print("Possible issues:")
        print("1. FPGA not transmitting")
        print("2. Wrong UART pin")
        print("3. Hardware connection issue")
        print("4. FPGA not programmed correctly")

def monitor_uart(port, baud):
    """Monitor UART for continuous data"""
    try:
        ser = serial.Serial(port, baud, timeout=1)
        ser.rts = False
        ser.dtr = False
        
        print(f"Monitoring {port} at {baud} baud...")
        print("Press Ctrl+C to stop")
        print("-" * 50)
        
        # Buffer to track recent bytes
        buffer = deque(maxlen=100)
        total_bytes = 0
        start_time = time.time()
        
        last_print_time = start_time
        last_byte = None
        heartbeat_count = 0
        
        try:
            while True:
                current_time = time.time()
                
                if ser.in_waiting > 0:
                    data = ser.read(ser.in_waiting)
                    total_bytes += len(data)
                    
                    for byte in data:
                        hex_byte = f"0x{byte:02x}"
                        ascii_char = chr(byte) if 32 <= byte <= 126 else "."
                        buffer.append(byte)
                        
                        # Check for 0x55 heartbeat
                        if byte == 0x55:
                            heartbeat_count += 1
                            if last_byte == 0x55:
                                print(f"Heartbeat sequence detected! Total: {heartbeat_count}")
                            else:
                                print(f"0x55 heartbeat #{heartbeat_count}")
                        
                        last_byte = byte
                
                # Print status every 5 seconds
                if current_time - last_print_time > 5:
                    elapsed = current_time - start_time
                    rate = total_bytes / elapsed if elapsed > 0 else 0
                    print(f"Status: {total_bytes} bytes total, {rate:.1f} bytes/sec")
                    last_print_time = current_time
                
                time.sleep(0.01)
                
        except KeyboardInterrupt:
            elapsed = time.time() - start_time
            rate = total_bytes / elapsed if elapsed > 0 else 0
            
            print(f"\nMonitoring stopped.")
            print(f"Total bytes: {total_bytes}")
            print(f"Duration: {elapsed:.1f} seconds")
            print(f"Average rate: {rate:.1f} bytes/sec")
            print(f"Heartbeats (0x55): {heartbeat_count}")
            
            # Analyze recent data
            if buffer:
                recent_hex = ' '.join([f"0x{b:02x}" for b in list(buffer)[-20:]])
                print(f"Recent data: {recent_hex}")
            
            ser.close()
            
    except Exception as e:
        print(f"Error monitoring UART: {e}")

if __name__ == "__main__":
    main()