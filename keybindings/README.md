# Keybindings

A collection of tested keyboard shortcuts for [Omarchy](https://omarchy.org)
that you can add to any Omarchy system in one step.

Each shortcut here has been tried on a real Omarchy install. All of them live
in a single Hyprland file, [`hypr/keybindings.lua`](hypr/keybindings.lua), so
installing, updating, or removing the whole set takes one command.

## Install

From a terminal inside your Hyprland session:

```bash
cd ~/Work/omarchy-apps/keybindings
./install.sh
```

The installer:

- Copies `hypr/keybindings.lua` to `~/.config/hypr/keybindings.lua`. If you
  changed that file, it is backed up first as `keybindings.lua.bak.<date>`.
- Adds one `require("hypr.keybindings")` line to the end of
  `~/.config/hypr/bindings.lua`, only once.
- Reloads Hyprland and stops with an error if `hyprctl configerrors` reports
  a problem.

It never edits Omarchy's own defaults in `/usr/share/omarchy`. Running it
again updates the shortcuts.

### Update

```bash
cd ~/Work/omarchy-apps && git pull
cd keybindings && ./install.sh
```

### Uninstall

```bash
cd ~/Work/omarchy-apps/keybindings
./uninstall.sh
```

This removes `~/.config/hypr/keybindings.lua` and its `require` line. Any
Omarchy default that a shortcut here replaced comes back after the reload.

## Requirements

- Omarchy with the Lua Hyprland config (Hyprland 0.56 or newer). If
  `~/.config/hypr/hyprland.lua` is missing, run `omarchy update` first.
- `tmux` for the terminal and tmux shortcuts (installed by default on
  Omarchy; otherwise `omarchy pkg add tmux`).

## Shortcuts

| Shortcut | Action | Group |
| --- | --- | --- |
| `Super + Alt + Return` | New terminal inside a new tmux session | [Terminal and tmux](#terminal-and-tmux) |
| `Super + Shift + Alt + Return` | Reattach to the most recent tmux session, or create `Work` | [Terminal and tmux](#terminal-and-tmux) |

After installing, all active shortcuts (Omarchy's and these) are listed by:

```bash
omarchy menu keybindings --print
```

### Terminal and tmux

Keeps a plain terminal on `Super + Return` and gives tmux two shortcuts: the
shorter chord for a fresh session, the longer one to go back to where you
were.

| Shortcut | Action | Omarchy default it changes |
| --- | --- | --- |
| `Super + Return` | Plain terminal, no tmux | None (left as is) |
| `Super + Alt + Return` | New terminal inside a **new** tmux session | Replaces "Tmux" (reattach), which moves to the next row |
| `Super + Shift + Alt + Return` | Reattach to the **most recent** tmux session; create `Work` if none is running | None (new chord) |

**`Super + Alt + Return`** runs:

```bash
omarchy-launch-terminal tmux new-session
```

- `omarchy-launch-terminal` opens your default terminal in the current
  directory of the focused terminal window, or in `$HOME` when the focused
  window is not a terminal.
- `tmux new-session` without a name gives each session a number (`0`, `1`,
  ...). Every press creates an independent session.

**`Super + Shift + Alt + Return`** runs Omarchy's own `terminal-tmux`
launcher:

```bash
omarchy-launch-terminal bash -c "tmux attach || tmux new -s Work"
```

- `tmux attach` with no target joins the most recently used session, whatever
  its name. A session you ended with `exit` no longer exists, so it is not
  "the last closed session".
- Closing the terminal window only detaches the session. It keeps running in
  the background, and this shortcut brings it back.
- When no session is running (for example, after a reboot), it creates one
  named `Work`.

To always return to `Work` instead of the most recent session, change that
line in `hypr/keybindings.lua` to:

```lua
o.bind("SUPER + SHIFT + ALT + RETURN", "Tmux (Work session)", "omarchy-launch-terminal tmux new-session -A -s Work")
```

#### Useful tmux keys

From Omarchy's default `~/.config/tmux/tmux.conf`. The prefix is
`Ctrl + Space` (`Ctrl + b` also works).

| Keys | Action |
| --- | --- |
| `Prefix`, then `R` | Rename the current session |
| `Prefix`, then `$` | Rename the current session (tmux built-in) |
| `Prefix`, then `r` | Rename the current window |
| `Prefix`, then `d` | Detach from the session (it keeps running) |
| `Prefix`, then `s` | Choose a session from a list |
| `Prefix`, then `?` | Show all tmux keybindings |
| `Super + Alt + K` | Omarchy menu with all tmux keybindings |

From the command line: `tmux ls`, `tmux attach -t <name>`,
`tmux rename-session <name>`.

## Adding a shortcut

1. Add it to `hypr/keybindings.lua` under a group heading comment. Use
   `o.bind` for a new chord and `o.rebind` to replace an Omarchy default.
2. Check the chord first. A chord already in use is listed by:

   ```bash
   omarchy menu keybindings --print | grep -i 'SUPER + ALT + RETURN'
   ```

3. Run `./install.sh` and test the shortcut.
4. Add it to the [Shortcuts](#shortcuts) table and, for a new group, add a
   section that explains what it runs.

Shortcuts that belong to an app in this repository (for example, the numpad
mouse or VozClip) stay in that app's folder and are installed by its own
installer.

## Changes

- Terminal and tmux: `Super + Alt + Return` opens a new tmux session;
  `Super + Shift + Alt + Return` reattaches to the last one.
