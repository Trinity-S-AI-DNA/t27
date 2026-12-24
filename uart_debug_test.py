#!/usr/bin/env python3

import serial
import time
import sys
from datetime import datetime

def basic_serial_test(port='/dev/cu.usbserial-1130', baudrate=160000):
    """
    Basic serial port test to verify connectivity and baud rate detection
    """
    print(f"Basic Serial Port Test")
    print(f"Port: {port}")
    print(f"Baud rate: {baudrate}")
    print("="*50)
    
    try:
        # Test with different baud rates
        test_rates = [9600, 19200, 38400, 57600, 115200, 160000, 230400, 460800, 921600]
        
        for rate in test_rates:
            print(f"\nTesting at {rate} baud...")
            try:
                ser = serial.Serial(port, rate, timeout=2)
                print(f"  Port opened at {rate} baud")
                
                # Try to read any existing data
                if ser.in_waiting:
                    data = ser.read(ser.in_waiting)
                    print(f"  Found {len(data)} bytes: {data.hex()}")
                else:
                    print(f"  No data available")
                
                # Try to write test data
                test_data = b'\x55\xAA\xFF'
                ser.write(test_data)
                print(f"  Sent {len(test_data)} bytes: {test_data.hex()}")
                
                # Check for echo (if any)
                time.sleep(0.1)
                if ser.in_waiting:
                    echo = ser.read(ser.in_waiting)
                    print(f"  Echo received: {echo.hex()}")
                
                ser.close()
                print(f"  Port closed")
                
                # If we got any data, that's interesting
                if len(data) > 0 or len(echo) > 0:
                    print(f"  ⚠ UNEXPECTED DATA at {rate} baud!")
                    
            except serial.SerialException as e:
                print(f"  ❌ Error at {rate} baud: {e}")
            except Exception as e:
                print(f"  ⚠ Other error at {rate} baud: {e}")
            
            time.sleep(0.5)  # Delay between tests
        
        print(f"\n" + "="*50)
        print("Basic test complete")
        print(f"If no data received at any baud rate:")
        print(f"1. Check if FPGA is powered and programmed")
        print(f"2. Verify UART circuit connections")
        print(f"3. Check if CP2102N driver is working properly")
        print(f"4. Try different pin assignments in design")
        
        return False
        
    except Exception as e:
        print(f"❌ Fatal error: {e}")
        return False

def loopback_test(port='/dev/cu.usbserial-1130', baudrate=160000):
    """
    Simple loopback test if available
    """
    print(f"\nLoopback Test")
    print(f"Port: {port}")
    print(f"Baud rate: {baudrate}")
    print("="*30)
    
    try:
        ser = serial.Serial(port, baudrate, timeout=5)
        print(f"Port opened")
        
        # Send test pattern
        test_patterns = [b'\x55', b'\xAA', b'\x55\xAA', b'\x00\xFF', b'\x55\xAA\xFF']
        
        for pattern in test_patterns:
            ser.write(pattern)
            print(f"Sent: {pattern.hex()}")
            
            # Wait for potential echo
            time.sleep(0.1)
            
            if ser.in_waiting:
                received = ser.read(ser.in_waiting)
                print(f"Received: {received.hex()}")
                if received == pattern:
                    print(f"  ✓ MATCH - Loopback detected!")
            else:
                print(f"  No response")
        
        ser.close()
        return True
        
    except Exception as e:
        print(f"❌ Loopback test failed: {e}")
        return False

if __name__ == "__main__":
    port = sys.argv[1] if len(sys.argv) > 1 else '/dev/cu.usbserial-1130'
    
    print("M5 FPGA UART Debug Test")
    print("="*50)
    
    # Test 1: Basic connectivity
    basic_serial_test(port)
    
    # Test 2: Loopback if available
    loopback_test(port)