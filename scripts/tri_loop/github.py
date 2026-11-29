#!/usr/bin/env python3
import sys
import json

def main():
    scope = "repo,issues,pull_requests"
    args = sys.argv[2:]
    i = 0
    while i < len(args):
        if args[i] == "--scope" and i + 1 < len(args):
            scope = args[i + 1]
            i += 2
        else:
            i += 1

    valid_scopes = ["repo,issues,pull_requests", "repo", "none"]
    is_valid = scope in valid_scopes

    print("GITHUB_CONNECT:" + json.dumps({"scope": scope, "valid": is_valid}))

    if is_valid:
        print(f"Note: GitHub connector scope set to: {scope}")
        print("To actually enable, run: tri github connect --scope repo,issues,pull_requests")
    else:
        print("Note: No connector changes made - invalid scope")

if __name__ == "__main__":
    main()
