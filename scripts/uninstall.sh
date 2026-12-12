#!/bin/bash
# Remove Kanmli from the input sources and delete the app.
# Learned words stay in ~/Library/Application Support/Kanmli unless you pass --purge.
set -euo pipefail
DEST="$HOME/Library/Input Methods/Kanmli.app"
if [ -x "$DEST/Contents/MacOS/Kanmli" ]; then
  "$DEST/Contents/MacOS/Kanmli" --disable || true
fi
pkill -x Kanmli 2>/dev/null || true
rm -rf "$DEST"
echo "removed $DEST"
if [ "${1:-}" = "--purge" ]; then
  rm -rf "$HOME/Library/Application Support/Kanmli"
  defaults delete org.kanmli.inputmethod.Kanmli 2>/dev/null || true
  echo "removed learned words and settings"
else
  echo "kept learned words in ~/Library/Application Support/Kanmli (scripts/uninstall.sh --purge deletes them)"
fi
echo "If Kanmli still shows in the keyboard menu, remove it in System Settings → Keyboard → Text Input → Edit…, or log out and in."
