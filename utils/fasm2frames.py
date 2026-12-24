#!/usr/bin/env python3
"""
Wrapper for prjxray fasm2frames.py - converts FASM to frames format
for xc7frames2bit consumption.

Calls the real fasm2frames.py directly (import-based) to avoid the
infinite recursion that occurred when this wrapper called itself
via subprocess.
"""

import sys
import os

# Add t27 root to path so we can import the real fasm2frames module
sys.path.insert(0, "/Users/playom/t27")

from fasm2frames import main

if __name__ == "__main__":
    sys.exit(main())