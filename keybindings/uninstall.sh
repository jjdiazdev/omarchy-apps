#!/bin/bash
# Removes the extra keybindings: the Hyprland config and its require line.
# Omarchy's default shortcuts come back after the reload.
set -euo pipefail

HYPR_DIR="$HOME/.config/hypr"
CONFIG_FILE="$HYPR_DIR/keybindings.lua"
BINDINGS_FILE="$HYPR_DIR/bindings.lua"

say() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }

if [[ -f "$BINDINGS_FILE" ]] && grep -qF 'require("hypr.keybindings")' "$BINDINGS_FILE"; then
  say "Removing the keybindings from $BINDINGS_FILE"
  sed -i -e '/^-- Extra keybindings: see ~\/.config\/hypr\/keybindings.lua$/d' \
         -e '/^require("hypr.keybindings")$/d' "$BINDINGS_FILE"
fi

if [[ -f "$CONFIG_FILE" ]]; then
  say "Removing $CONFIG_FILE"
  rm "$CONFIG_FILE"
fi

if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
  say "Reloading Hyprland"
  hyprctl reload >/dev/null
fi

say "The extra keybindings are uninstalled."
