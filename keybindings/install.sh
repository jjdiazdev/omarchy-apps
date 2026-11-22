#!/bin/bash
# Installs the extra keybindings on an Omarchy system: copies the Hyprland
# config and loads it from bindings.lua. Safe to run again to update.
set -euo pipefail

APP_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
HYPR_DIR="$HOME/.config/hypr"
CONFIG_FILE="$HYPR_DIR/keybindings.lua"
BINDINGS_FILE="$HYPR_DIR/bindings.lua"
REQUIRE_LINE='require("hypr.keybindings")'

say() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31mError:\033[0m %s\n' "$*" >&2; exit 1; }

# --- Checks -----------------------------------------------------------------

[[ $EUID -ne 0 ]] || fail "Run this as your normal user, not root."
command -v hyprctl >/dev/null || fail "hyprctl not found. Hyprland is required."
[[ -f "$HYPR_DIR/hyprland.lua" ]] || fail "$HYPR_DIR/hyprland.lua not found. These keybindings need Omarchy with the Lua Hyprland config (Hyprland 0.56 or newer). Update with: omarchy update"
[[ -f "$BINDINGS_FILE" ]] || fail "$BINDINGS_FILE not found."

if ! command -v tmux >/dev/null; then
  printf '\033[1;33mWarning:\033[0m tmux is not installed; the tmux shortcuts will not work.\n'
  printf 'Install it with: omarchy pkg add tmux\n'
fi

# --- Hyprland config --------------------------------------------------------

if [[ -f "$CONFIG_FILE" ]] && ! cmp -s "$APP_DIR/hypr/keybindings.lua" "$CONFIG_FILE"; then
  backup="$CONFIG_FILE.bak.$(date +%Y%m%d%H%M%S)"
  say "Backing up your existing $CONFIG_FILE to $backup"
  cp "$CONFIG_FILE" "$backup"
fi
say "Installing $CONFIG_FILE"
install -Dm644 "$APP_DIR/hypr/keybindings.lua" "$CONFIG_FILE"

if grep -qF "$REQUIRE_LINE" "$BINDINGS_FILE"; then
  say "$BINDINGS_FILE already loads the keybindings"
else
  say "Adding $REQUIRE_LINE to $BINDINGS_FILE"
  printf '\n-- Extra keybindings: see ~/.config/hypr/keybindings.lua\n%s\n' "$REQUIRE_LINE" >> "$BINDINGS_FILE"
fi

# --- Reload -----------------------------------------------------------------

if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
  say "Reloading Hyprland"
  hyprctl reload >/dev/null
  errors=$(hyprctl configerrors 2>/dev/null || true)
  [[ -z "${errors//[[:space:]]/}" ]] || fail "Hyprland reports config errors:
$errors"
else
  say "Not inside a Hyprland session. The keybindings load at the next login."
fi

say "Done. List them with: omarchy menu keybindings --print"
