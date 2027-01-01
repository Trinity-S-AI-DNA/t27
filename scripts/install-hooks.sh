#!/usr/bin/env bash
# Install DSH pre-push secret gate: set core.hooksPath to .githooks.
# Run once per clone/worktree:
#   ./scripts/install-hooks.sh
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"

if [ ! -f ".githooks/pre-push" ]; then
  echo "❌ .githooks/pre-push not found" >&2
  exit 1
fi

chmod +x .githooks/pre-push

git config core.hooksPath .githooks

echo "✅ core.hooksPath set to .githooks"
echo "   Pre-push gitleaks gate is active."
