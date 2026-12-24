#!/usr/bin/env python3
import serial
import time

def capture(baud, label):
    try:
        ser = serial.Serial(f"/dev/cu.usbserial-1330", baud, timeout=3)
        print(f"{label}: Opened at {baud} baud")
        time.sleep(2)  # Wait for FPGA startup
        data = ser.read(1024)
        print(f"{label}: Read {len(data)} bytes: {data[:80]!r}")
        if data:
            time.sleep(1)
            more = ser.read(1024)
            print(f"{label}: Additional {len(more)} bytes: {more[:80]!r}")
        ser.close()
        return data
    except Exception as e:
        print(f"{label}: Error: {e}")
        return b''

if __name__ == "__main__":
    print("=== UART Capture Test ===")
    d1 = capture(115200, "115200")
    d2 = capture(160000, "160000")
    
    # Save whatever we got
    with open("evidence/ddr3_test.log", "wb") as f:
        if d1:
            f.write(b"=== 115200 baud ===\n")
            f.write(d1)
            f.write(b"\n")
        if d2:
            f.write(b"=== 160000 baud ===\n")
            f.write(d2)
            f.write(b"\n")
    print("Saved to evidence/ddr3_test.log")