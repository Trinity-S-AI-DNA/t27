#!/usr/bin/env python3

"""
LED Verification Script for M5 FPGA Implementation
Target: ALINX AX7203 LED B13 (led_d5) at ~1Hz blinking
Method: Visual inspection through available camera or other means
"""

import time
import sys
import subprocess
from datetime import datetime

def check_camera_availability():
    """Check if camera is available for visual inspection"""
    try:
        # Check if camera is available
        result = subprocess.run(['system_profiler', 'SPCameraDataType'], 
                              capture_output=True, text=True, timeout=10)
        if "Camera:" in result.stdout and "No" not in result.stdout:
            return True
        return False
    except Exception as e:
        print(f"Camera check failed: {e}")
        return False

def check_led_indicators():
    """Check for any LED indicators that might be visible"""
    led_patterns = {
        "led_d5": {"name": "LED B13", "expected_pattern": "~1Hz blinking", "target": "M5 verification"},
        "led_d6": {"name": "LED B14", "note": "Other system indicator"},
        "led_d7": {"name": "LED B15", "note": "Other system indicator"},
    }
    
    print("LED Verification Status")
    print("=" * 50)
    print(f"Timestamp: {datetime.now().isoformat()}")
    print()
    
    # Check each LED pattern
    for led_id, led_info in led_patterns.items():
        status = "UNKNOWN (not accessible)"
        if led_id == "led_d5":
            status = "TARGET LED - Expected ~1Hz blinking"
        print(f"{led_info['name']} ({led_id}): {status}")
        if "expected_pattern" in led_info:
            print(f"  Expected: {led_info['expected_pattern']}")
        print(f"  Purpose: {led_info.get('note', 'M5 verification')}")
        print()
    
    return led_patterns

def verify_led_b13():
    """Specific verification for LED B13 (led_d5)"""
    led_d5_info = {
        "name": "LED B13",
        "fpga_pin": "led_d5", 
        "expected_pattern": "~1Hz blinking (active low)",
        "verification_method": "Visual inspection",
        "status": "NOT VERIFIED (camera access required)",
        "notes": [
            "M5 design should blink LED B13 at ~1Hz",
            "Active low logic (LED ON = 0)",
            "Visual verification needed"
        ]
    }
    
    print("LED B13 (led_d5) Specific Verification")
    print("=" * 50)
    print(f"Timestamp: {datetime.now().isoformat()}")
    print()
    
    print(f"LED Name: {led_d5_info['name']}")
    print(f"FPGA Pin: {led_d5_info['fpga_pin']}")
    print(f"Expected Pattern: {led_d5_info['expected_pattern']}")
    print(f"Verification Method: {led_d5_info['verification_method']}")
    print()
    
    print("Verification Status:")
    print(f"  Status: {led_d5_info['status']}")
    print()
    
    print("Verification Notes:")
    for note in led_d5_info['notes']:
        print(f"  - {note}")
    
    return led_d5_info

def main():
    print("M5 LED Verification Script")
    print("=" * 50)
    print()
    
    # Check camera availability
    camera_available = check_camera_availability()
    print(f"Camera Available: {camera_available}")
    print()
    
    # Check LED indicators
    led_patterns = check_led_indicators()
    
    # Specific LED B13 verification
    led_d5_info = verify_led_b13()
    
    print()
    print("Next Steps:")
    print("1. If camera is available, perform visual inspection of LED B13")
    print("2. Look for ~1Hz blinking pattern (active low)")
    print("3. Document visual findings")
    print("4. If no camera available, alternative verification methods needed")
    print()
    
    # Summary
    verification_summary = {
        "timestamp": datetime.now().isoformat(),
        "camera_available": camera_available,
        "led_d5_target": led_d5_info,
        "verification_complete": False,
        "next_steps": "Visual inspection required"
    }
    
    print("Verification Summary:")
    print(f"- Timestamp: {verification_summary['timestamp']}")
    print(f"- Camera Available: {verification_summary['camera_available']}")
    print(f"- LED B13 Target: {verification_summary['led_d5_target']['status']}")
    print(f"- Verification Complete: {verification_summary['verification_complete']}")
    print(f"- Next Steps: {verification_summary['next_steps']}")
    
    return verification_summary

if __name__ == "__main__":
    main()