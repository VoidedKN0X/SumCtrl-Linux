#!/bin/sh
# Build SumCtrl for the phone here, then install it into the phone user's ~/.local
# (no root needed): binary, app-grid entry and icon.
#   PHONE=user@172.16.42.1 scripts/install-phone.sh
set -eu
cd "$(dirname "$0")/.."
PHONE="${PHONE:-user@172.16.42.1}"
SSH_OPTS="${SSH_OPTS:-}"
PROFILE="${PROFILE:-release}"
sh scripts/build-phone.sh --profile "$PROFILE"
tar -cf - -C target/aarch64-unknown-linux-musl/"$PROFILE" sumctrl -C "$PWD/data" com.vknxworks.SumCtrl.desktop -C "$PWD/data/icons" com.vknxworks.SumCtrl.png |
ssh $SSH_OPTS "$PHONE" 'set -e
  d=$(mktemp -d); tar -xf - -C "$d"
  mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps
  install -m 755 "$d/sumctrl" ~/.local/bin/sumctrl
  sed "s#^Exec=sumctrl#Exec=$HOME/.local/bin/sumctrl#" "$d/com.vknxworks.SumCtrl.desktop" > ~/.local/share/applications/com.vknxworks.SumCtrl.desktop
  install -m 644 "$d/com.vknxworks.SumCtrl.png" ~/.local/share/icons/hicolor/256x256/apps/
  # A running instance keeps the old binary.
  pkill -x sumctrl 2>/dev/null || true
  rm -rf "$d"
  gtk4-update-icon-cache -q -t -f ~/.local/share/icons/hicolor 2>/dev/null || true
  update-desktop-database -q ~/.local/share/applications 2>/dev/null || true
  echo "installed: ~/.local/bin/sumctrl"'
