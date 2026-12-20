#!/usr/bin/env python3
"""Capture the T27OS window for visual regression testing.

Filter: T27OS.app window first, fallback to Terminal.app window running t27os-pty.
Uses AppleScript to find windows, screencapture -l to capture.
Usage: python3 screenshot-capture.py [output_path]
"""

import subprocess
import sys


def find_t27os_app_window():
    """Find T27OS.app window ID."""
    script = '''
    tell application "System Events"
        set foundId to 0
        set maxArea to 0
        try
            tell process "T27OS"
                repeat with w in (every window)
                    try
                        set sz to size of w
                        set area to (item 1 of sz) * (item 2 of sz)
                        if area > maxArea then
                            set maxArea to area
                            set foundId to id of w
                        end if
                    end try
                end repeat
            end tell
        end try
        return foundId
    end tell
    '''
    result = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=10)
    if result.returncode != 0:
        print(f"ERROR: osascript failed: {result.stderr}", file=sys.stderr)
        return None
    output = result.stdout.strip()
    try:
        return int(output)
    except ValueError:
        print(f"ERROR: Could not parse window ID from: {output}", file=sys.stderr)
        return None


def find_terminal_with_t27os():
    """Fallback: find Terminal window running t27os-pty."""
    script = '''
    tell application "System Events"
        set foundId to 0
        set maxArea to 0
        tell application "Terminal"
            repeat with w in (every window)
                try
                    set sz to size of w
                    set area to (item 1 of sz) * (item 2 of sz)
                    if area > maxArea then
                        set maxArea to area
                        set foundId to id of w
                    end if
                end try
            end repeat
        end tell
        return foundId
    end tell
    '''
    result = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=10)
    if result.returncode != 0:
        print(f"ERROR: osascript failed: {result.stderr}", file=sys.stderr)
        return None
    output = result.stdout.strip()
    try:
        return int(output)
    except ValueError:
        print(f"ERROR: Could not parse window ID from: {output}", file=sys.stderr)
        return None


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/t27os_capture.png"
    window_id = find_t27os_app_window()
    source = "T27OS.app"
    if window_id is None or window_id == 0:
        print("No T27OS.app window found, trying Terminal fallback...", file=sys.stderr)
        window_id = find_terminal_with_t27os()
        source = "Terminal.app"
    if window_id is None or window_id == 0:
        print("ERROR: No window found", file=sys.stderr)
        sys.exit(1)
    print(f"Capturing {source} window ID {window_id}...", file=sys.stderr)
    result = subprocess.run(["screencapture", "-l", str(window_id), "-o", out], capture_output=True, text=True)
    if result.returncode != 0:
        print(f"ERROR: screencapture failed: {result.stderr}", file=sys.stderr)
        sys.exit(1)
    print(f"Saved to {out}", file=sys.stderr)
    print(f"Source: {source}, Window ID: {window_id}")


if __name__ == "__main__":
    main()
