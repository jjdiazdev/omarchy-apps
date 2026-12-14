#!/bin/bash
# Installs sysmon (system monitor widget) on an Omarchy system from source:
# builds and installs the Arch package, installs the Hyprland config, applies
# the chosen settings, and starts the widget. Safe to run again to update.
#
# Usage: ./install.sh [options]
#
#   --layer desktop|overlay        desktop: on the wallpaper, under every window
#                                  overlay: always on top of every window
#   --style hud|rings|leds|strip   Look of the widget
#   --size <50-300>                Scale in percent
#   --position <corner>            top-left, top-right, bottom-left,
#                                  bottom-right, top, bottom
#   --glass on|off                 Translucent backdrop
#   --defaults                     Ask nothing; keep current or default settings
#   -h, --help                     Show this help
#
# With no options in a terminal, the installer asks for each setting.
# Every setting can be changed later with `sysmon <setting> <value>`.
set -euo pipefail

APP_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
HYPR_DIR="$HOME/.config/hypr"
CONFIG_FILE="$HYPR_DIR/sysmon.lua"
BINDINGS_FILE="$HYPR_DIR/bindings.lua"
REQUIRE_LINE='require("hypr.sysmon")'

say() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mWarning:\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31mError:\033[0m %s\n' "$*" >&2; exit 1; }
usage() { sed -n '/^# Usage:/,/^# Every setting/p' "$0" | sed 's/^# \{0,1\}//'; }

# --- Options -----------------------------------------------------------------

layer="" style="" size="" position="" glass="" ask=auto
one_of() { # value name choices...
  local value=$1 name=$2; shift 2
  for choice in "$@"; do [[ $value == "$choice" ]] && return 0; done
  fail "--$name must be one of: $*"
}
while [[ $# -gt 0 ]]; do
  case $1 in
    --layer) layer=${2:-}; one_of "$layer" layer desktop overlay; shift 2 ;;
    --style) style=${2:-}; one_of "$style" style hud rings leds strip; shift 2 ;;
    --size)
      size=${2:-}
      [[ $size =~ ^[0-9]+$ ]] && (( size >= 50 && size <= 300 )) || fail "--size must be a number from 50 to 300"
      shift 2 ;;
    --position) position=${2:-}; one_of "$position" position top-left top-right bottom-left bottom-right top bottom; shift 2 ;;
    --glass) glass=${2:-}; one_of "$glass" glass on off; shift 2 ;;
    --defaults) ask=no; shift ;;
    -h|--help) usage; exit 0 ;;
    *) fail "unknown option: $1 (see ./install.sh --help)" ;;
  esac
done
# Any option means the user already decided; ask only with none, in a terminal.
if [[ $ask == auto ]]; then
  if [[ -z "$layer$style$size$position$glass" && -t 0 && -t 1 ]]; then ask=yes; else ask=no; fi
fi

# --- Checks -----------------------------------------------------------------

[[ $EUID -ne 0 ]] || fail "Run this as your normal user, not root. It asks for sudo when needed."
command -v pacman >/dev/null || fail "pacman not found. This installer is for Omarchy (Arch Linux)."
command -v hyprctl >/dev/null || fail "hyprctl not found. Hyprland is required."
[[ -f "$HYPR_DIR/hyprland.lua" ]] || fail "$HYPR_DIR/hyprland.lua not found. sysmon needs Omarchy with the Lua Hyprland config (Hyprland 0.56 or newer). Update with: omarchy update"
[[ -f "$BINDINGS_FILE" ]] || fail "$BINDINGS_FILE not found."

# Warn when another binding already uses the toggle chord.
if command -v omarchy >/dev/null; then
  taken=$(omarchy menu keybindings --print 2>/dev/null \
    | grep -iE '^SUPER CTRL \+ M ' | grep -viE 'system monitor widget' || true)
  if [[ -n "$taken" ]]; then
    warn "this shortcut is already in use and will be shared:"
    printf '%s\n' "$taken"
    printf 'Edit %s after installing to pick another key.\n' "$CONFIG_FILE"
  fi
fi

# --- Questions --------------------------------------------------------------

# Current values (from an earlier install) are offered as the defaults.
current() { # key default
  local file="${XDG_CONFIG_HOME:-$HOME/.config}/sysmon/sysmon.conf" value=""
  [[ -f $file ]] && value=$(sed -n "s/^$1=//p" "$file" | tail -n1)
  printf '%s' "${value:-$2}"
}

choose() { # header default choices... ; prints the choice
  local header=$1 default=$2; shift 2
  if command -v gum >/dev/null; then
    gum choose --header "$header" --selected "$default" "$@"
  else
    local reply
    read -r -p "$header [$*] ($default): " reply </dev/tty
    printf '%s' "${reply:-$default}"
  fi
}

if [[ $ask == yes ]]; then
  say "Set up the widget (change any of it later with: sysmon help)"
  layer=$(choose "Where should the widget live?  desktop = under windows, overlay = above everything" \
    "$(current layer desktop)" desktop overlay)
  style=$(choose "Pick a style  (hud: thin bars · rings: gauges · leds: segments · strip: one row with history)" \
    "$(current style hud)" hud rings leds strip)
  size=$(choose "Size in percent" "$(current size 100)" 75 90 100 110 125 150 175 200)
  position=$(choose "Corner of the screen" "$(current position top-right)" \
    top-right top-left bottom-right bottom-left top bottom)
  glass=$(choose "Translucent backdrop behind the widget?" "$(current glass off)" off on)
  # Re-check answers typed by hand when gum is missing.
  one_of "$layer" layer desktop overlay
  one_of "$style" style hud rings leds strip
  [[ $size =~ ^[0-9]+$ ]] && (( size >= 50 && size <= 300 )) || fail "size must be a number from 50 to 300"
  one_of "$position" position top-left top-right bottom-left bottom-right top bottom
  one_of "$glass" glass on off
fi

# --- Build and install the package -----------------------------------------

say "Installing build dependencies"
sudo pacman -S --needed --noconfirm base-devel qt6-base qt6-declarative qt6-wayland layer-shell-qt

say "Building and installing the sysmon package"
rm -rf "$APP_DIR/build"
(cd "$APP_DIR/pkgbuild" && makepkg -fsi --noconfirm)

# --- Settings ---------------------------------------------------------------

[[ -n $layer ]] && sysmon layer "$layer"
[[ -n $style ]] && sysmon style "$style"
[[ -n $size ]] && sysmon size "$size"
[[ -n $position ]] && sysmon position "$position"
[[ -n $glass ]] && sysmon glass "$glass"
say "Settings: $(sysmon config | grep -E '^(layer|style|size|position|glass)=' | tr '\n' ' ')"

# --- Hyprland config --------------------------------------------------------

if [[ -f "$CONFIG_FILE" ]] && ! cmp -s "$APP_DIR/hypr/sysmon.lua" "$CONFIG_FILE"; then
  backup="$CONFIG_FILE.bak.$(date +%Y%m%d%H%M%S)"
  say "Backing up your existing $CONFIG_FILE to $backup"
  cp "$CONFIG_FILE" "$backup"
fi
say "Installing $CONFIG_FILE"
install -Dm644 "$APP_DIR/hypr/sysmon.lua" "$CONFIG_FILE"

if grep -qF "$REQUIRE_LINE" "$BINDINGS_FILE"; then
  say "$BINDINGS_FILE already loads sysmon"
else
  say "Adding $REQUIRE_LINE to $BINDINGS_FILE"
  printf '\n-- System monitor widget: see ~/.config/hypr/sysmon.lua\n%s\n' "$REQUIRE_LINE" >> "$BINDINGS_FILE"
fi

# --- Start ------------------------------------------------------------------

# The widget needs a Wayland display. A shell can know about Hyprland
# (HYPRLAND_INSTANCE_SIGNATURE) and still have no WAYLAND_DISPLAY: tmux, for
# one, drops it from new panes. Started like that, Qt finds no display and
# aborts. Take the display from the session's systemd environment, which
# Hyprland (via uwsm) keeps current, and start nothing if there is none.
wayland_display_ok() {
  [[ -n "${WAYLAND_DISPLAY:-}" ]] || return 1
  local socket=$WAYLAND_DISPLAY
  [[ $socket == /* ]] || socket="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/$socket"
  [[ -S $socket ]]
}

if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]] && ! wayland_display_ok; then
  session_display=$(systemctl --user show-environment 2>/dev/null | sed -n 's/^WAYLAND_DISPLAY=//p')
  if [[ -n $session_display ]]; then
    export WAYLAND_DISPLAY=$session_display
    wayland_display_ok || unset WAYLAND_DISPLAY
  fi
fi

if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
  say "Reloading Hyprland"
  hyprctl reload >/dev/null
  errors=$(hyprctl configerrors 2>/dev/null || true)
  [[ -z "${errors//[[:space:]]/}" ]] || warn "Hyprland reports config errors:"$'\n'"$errors"
fi

if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]] && ! wayland_display_ok; then
  warn "This shell has no Wayland display (WAYLAND_DISPLAY), so the widget was not started."
  say "Start it from a terminal in your Hyprland session with: setsid -f sysmon daemon"
  say "Otherwise it starts on its own at your next login."
elif [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
  # Restart the widget so an update runs the new binary.
  pkill -x sysmon 2>/dev/null || true
  sleep 0.3
  setsid -f sysmon daemon >/dev/null 2>&1
  sleep 0.5
  if sysmon status | grep -q '^running'; then
    say "sysmon is running"
  else
    fail "The widget did not start. Run 'sysmon daemon' in a terminal to see why."
  fi
else
  say "Not inside a Hyprland session. Log in to Hyprland; the widget starts on its own."
fi

say "Done. Super + Ctrl + M shows or hides the widget. Drag it by its grip; the pin switches desktop/overlay."
say "Change anything later: sysmon help"
