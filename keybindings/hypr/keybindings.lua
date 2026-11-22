-- Extra keybindings for Omarchy / Hyprland.
--
-- Installed by keybindings/install.sh as ~/.config/hypr/keybindings.lua and
-- loaded from ~/.config/hypr/bindings.lua with require("hypr.keybindings").
--
-- Use o.bind for a new shortcut and o.rebind to replace an Omarchy default.
-- Each group below is documented in keybindings/README.md.

-- ---------------------------------------------------------------------------
-- Terminal and tmux
-- Super + Return (Omarchy default) stays a plain terminal, without tmux.
-- ---------------------------------------------------------------------------

-- Super + Alt + Return: new terminal inside a new tmux session.
-- Replaces Omarchy's default "Tmux" binding on this chord.
o.rebind("SUPER + ALT + RETURN", "Terminal (new tmux session)", "omarchy-launch-terminal tmux new-session")

-- Super + Shift + Alt + Return: reattach to the most recent tmux session,
-- or create one named "Work" when none is running.
o.bind("SUPER + SHIFT + ALT + RETURN", "Tmux (last session)", { omarchy = "terminal-tmux" })
