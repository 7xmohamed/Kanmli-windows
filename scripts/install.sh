#!/bin/bash
# Install build/Kanmli.app into ~/Library/Input Methods and register it as an input source.
# Run scripts/build.sh first (or pass --build).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
[ "${1:-}" = "--build" ] && "$ROOT/scripts/build.sh"
SRC="$ROOT/build/Kanmli.app"
DEST_DIR="$HOME/Library/Input Methods"
DEST="$DEST_DIR/Kanmli.app"
[ -d "$SRC" ] || { echo "no $SRC: run scripts/build.sh first"; exit 1; }

# Keep a copy of the learned words (and the base profile and score) before an upgrade. The last 10
# copies are kept, together with the ones Kanmli makes before changing the base.
USER_DATA="$HOME/Library/Application Support/Kanmli/user"
if [ -d "$USER_DATA" ] && [ -n "$(ls -A "$USER_DATA" 2>/dev/null)" ]; then
  BACKUPS="$HOME/Library/Application Support/Kanmli/backups"
  mkdir -p "$BACKUPS"
  cp -R "$USER_DATA" "$BACKUPS/user-$(date +%Y%m%d-%H%M%S)"
  n=$(ls -1d "$BACKUPS"/user-* | wc -l | tr -d ' ')
  if [ "$n" -gt 10 ]; then
    ls -1d "$BACKUPS"/user-* | sort | head -n $((n - 10)) | while read -r old; do rm -rf "$old"; done
  fi
  echo "backed up learned words to $BACKUPS"
fi

mkdir -p "$DEST_DIR"
# A running copy keeps the old code: stop it (macOS starts the new one on the next key).
pkill -x Kanmli 2>/dev/null && sleep 0.5 || true
rm -rf "$DEST"
ditto "$SRC" "$DEST"
echo "installed $DEST"

# The first time: copy the learned words and settings of a build from before version 0.4, if there
# is one (the old folder is only read).
"$DEST/Contents/MacOS/Kanmli" --migrate
"$DEST/Contents/MacOS/Kanmli" --register
cat <<'MSG'

If Kanmli is not in the keyboard menu yet:
  System Settings → Keyboard → Text Input → Input Sources → Edit… → + → Arabic → Kanmli → Add.
If it is listed but typing does nothing, log out and back in once.
Learned words are kept in ~/Library/Application Support/Kanmli/.
MSG
