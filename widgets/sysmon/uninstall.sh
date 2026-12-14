#!/bin/bash
# Removes sysmon: the widget, the Hyprland config it added, and the package.
# Your settings in ~/.config/sysmon/ are kept for a later install.
set -euo pipefail

HYPR_DIR="$HOME/.config/hypr"
CONFIG_FILE="$HYPR_DIR/sysmon.lua"
BINDINGS_FILE="$HYPR_DIR/bindings.lua"
SETTINGS_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/sysmon"

say() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }

say "Stopping the widget"
pkill -x sysmon 2>/dev/null || true

if [[ -f "$BINDINGS_FILE" ]] && grep -qF 'require("hypr.sysmon")' "$BINDINGS_FILE"; then
  say "Removing sysmon from $BINDINGS_FILE"
  sed -i -e '/^-- System monitor widget: see ~\/.config\/hypr\/sysmon.lua$/d' \
         -e '/^require("hypr.sysmon")$/d' "$BINDINGS_FILE"
fi

if [[ -f "$CONFIG_FILE" ]]; then
  say "Removing $CONFIG_FILE"
  rm "$CONFIG_FILE"
fi

if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
  say "Reloading Hyprland"
  hyprctl reload >/dev/null
fi

if pacman -Q sysmon >/dev/null 2>&1; then
  say "Removing the sysmon package"
  sudo pacman -R --noconfirm sysmon
fi

if [[ -d "$SETTINGS_DIR" ]]; then
  say "Kept your settings in $SETTINGS_DIR (delete it to start fresh next time)"
fi

say "sysmon is uninstalled."
