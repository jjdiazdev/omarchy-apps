#!/bin/bash
# Installs VozClip (vozclip) on an Omarchy system from source: builds and
# installs the Arch package, sets up the Hyprland shortcut, window rule and
# autostart, and asks for the Deepgram API key. Safe to run again to update.
set -euo pipefail

APP_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
HYPR_DIR="$HOME/.config/hypr"

say() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mWarning:\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31mError:\033[0m %s\n' "$*" >&2; exit 1; }

# --- Checks -----------------------------------------------------------------

[[ $EUID -ne 0 ]] || fail "Run this as your normal user, not root. It asks for sudo when needed."
command -v pacman >/dev/null || fail "pacman not found. This installer is for Omarchy (Arch Linux)."
command -v hyprctl >/dev/null || fail "hyprctl not found. Hyprland is required."
[[ -f "$HYPR_DIR/hyprland.lua" ]] || fail "$HYPR_DIR/hyprland.lua not found. VozClip needs Omarchy with the Lua Hyprland config (Hyprland 0.56 or newer). Update with: omarchy update"
[[ -f "$HYPR_DIR/bindings.lua" ]] || fail "$HYPR_DIR/bindings.lua not found."
if pacman -Q vozclip-desktop >/dev/null 2>&1; then
  fail "The old 'vozclip-desktop' package is installed. Remove it first: vozclip-desktop setup --remove --yes && sudo pacman -R vozclip-desktop"
fi

# --- Build tools ------------------------------------------------------------

say "Installing build tools"
sudo pacman -S --needed --noconfirm base-devel git

# Rust: use the installed toolchain (rust or rustup); otherwise install rustup.
if ! pacman -T rust >/dev/null 2>&1 || ! command -v cargo >/dev/null; then
  if ! command -v rustup >/dev/null; then
    say "Installing rustup"
    sudo pacman -S --needed --noconfirm rustup
  fi
fi
if command -v rustup >/dev/null; then
  if ! rustup show active-toolchain >/dev/null 2>&1; then
    say "Installing the stable Rust toolchain"
    rustup default stable
  fi
  need="$(sed -n 's/^rust-version = "\(.*\)"/\1/p' "$APP_DIR/src-tauri/Cargo.toml")"
  have="$(rustc --version | awk '{print $2}')"
  if [[ -n "$need" ]] && [[ "$(printf '%s\n%s\n' "$need" "$have" | sort -V | head -1)" != "$need" ]]; then
    say "Updating Rust ($have → $need or newer)"
    rustup update stable --no-self-update
  fi
fi

# --- Build and install the package -----------------------------------------
# makepkg -s installs the runtime and build dependencies listed in the
# PKGBUILD (webkit2gtk-4.1, wtype, wl-clipboard, nodejs, npm, ...).

say "Building and installing the vozclip package (this takes a few minutes)"
(cd "$APP_DIR/pkgbuild" && makepkg -fsi --noconfirm)

# --- Hyprland integration ---------------------------------------------------

# Stop a running daemon so the new binary is used.
vozclip quit >/dev/null 2>&1 || true

if [[ -z "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
  say "Not inside a Hyprland session. Log in to Hyprland and run: vozclip setup"
  exit 0
fi

say "Setting up the SUPER + D shortcut, the overlay window rule and the autostart"
# --yes keeps the current dictation language (English on a new install) and
# applies the changes; backups go to ~/.local/state/vozclip/backups/.
vozclip setup --yes

setsid -f vozclip daemon >/dev/null 2>&1 || true
sleep 0.5

# --- API key ----------------------------------------------------------------

if ! vozclip key status >/dev/null 2>&1; then
  if [[ -t 0 ]]; then
    say "Paste your Deepgram API key (input is hidden)."
    say "The first time, the system may ask for a password for the 'vozclip' keyring: leave it empty."
    vozclip key set || warn "The key was not saved. Run later: vozclip key set"
  else
    warn "No Deepgram API key yet. Run: vozclip key set"
  fi
fi

# --- Check ------------------------------------------------------------------

vozclip doctor || warn "Fix the items marked above, then run: vozclip doctor"

say "Done. Hold SUPER + D, speak and release. Dictation language: English (change it with: vozclip language es)."
