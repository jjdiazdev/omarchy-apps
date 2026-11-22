#!/bin/bash
# Removes VozClip: the daemon, the Hyprland lines it added (your files are
# restored from its markers) and the package. Settings, history and the API
# key are kept; the end of the output says how to delete them.
set -euo pipefail

say() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }

if command -v vozclip >/dev/null; then
  say "Stopping the daemon"
  vozclip quit >/dev/null 2>&1 || true

  say "Removing the shortcut, window rule and autostart"
  vozclip setup --remove --yes || true
fi

if pacman -Q vozclip >/dev/null 2>&1; then
  say "Removing the vozclip package"
  sudo pacman -R --noconfirm vozclip
fi

say "VozClip is uninstalled."
cat <<'MSG'
Your settings, history and API key were kept. To delete them too:
  rm -rf ~/.config/vozclip ~/.local/share/vozclip ~/.local/state/vozclip
  secret-tool clear service vozclip username deepgram-api-key
MSG
