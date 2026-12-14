# System Monitor widget (`sysmon`)

A small, see-through widget for the Omarchy desktop that shows CPU, memory and
disk use: percentage, used / total, and what is free. It follows the colors of
the current Omarchy theme, live, and turns yellow at 70 % and red at 90 %.

It can live on the desktop (on the wallpaper, under every window) or float
above everything, in any corner of the screen, at any size, in one of four
styles. Every setting is a terminal command.

Open [`design/mockups.html`](design/mockups.html) in a browser to compare the
four styles with any theme.

## Styles

| Style | Look | Base size |
| --- | --- | --- |
| `hud` | Thin bars with 25/50/75 % marks; percent on the right, used and free below | 300 × 156 |
| `rings` | Three concentric 270° gauges (CPU, memory, disk) with a legend | 388 × 198 |
| `leds` | 20 segments per metric, lit by zone (accent, yellow, red) | 330 × 224 |
| `strip` | One low row for a screen edge, with a 60-second history behind CPU and memory | 552 × 58 |

## Install

From a terminal inside your Hyprland session:

```bash
cd ~/Work/omarchy-apps/widgets/sysmon
./install.sh
```

With no options, the installer asks where the widget lives, its style, size,
corner, and whether it gets a translucent backdrop. To decide up front instead:

```bash
./install.sh --layer overlay --style rings --size 120 --position bottom-right --glass on
./install.sh --defaults        # ask nothing; keep current or default settings
./install.sh --help
```

The installer builds and installs the `sysmon` package, installs
`~/.config/hypr/sysmon.lua` (loaded from `bindings.lua`), and starts the widget.
Hyprland starts it on every login. Run `./install.sh` again to update.

## Keys and mouse

| Input | Action |
| --- | --- |
| Super + Ctrl + M | Show or hide the widget |
| `sysmon drag`, then drag the widget anywhere | Move it (see below) |
| Click the check button (✓) in drag mode | Keep the new place and fix the widget there |
| Drag the grip (⠿, top right on hover) | Move the widget when lock is off |
| Click the pin (top right on hover) | Switch between desktop and overlay |

The grip and the pin appear only while the pointer is over the widget.

## Move the widget

```bash
sysmon drag          # the widget comes above every window, framed in the accent color
                     # drag it from anywhere to its new place
sysmon drag done     # or click its ✓ button: keep the place and fix it there
```

While in drag mode the widget is shown above every window, even when its layer
is `desktop`, so you can always reach it. `drag done` saves the place, puts the
widget back on its layer, and turns `lock` on, so it no longer catches clicks.
Run `sysmon lock off` to drag it by its grip again without drag mode.

Drag mode never survives a restart: the widget always starts fixed.

To place it exactly, use commands instead:

```bash
sysmon position bottom-left   # corner, or top / bottom for centered
sysmon offset 40 80           # pixels from that corner
```

## Commands

```text
sysmon show | hide | toggle            Show or hide the widget
sysmon status                          Whether it is running and visible
sysmon drag                            Drag mode: above every window, drag from anywhere
sysmon drag done                       Keep the new place and fix it there (lock on)
sysmon layer desktop|overlay           Under every window, or above every window
sysmon style hud|rings|leds|strip      Look of the widget
sysmon size <50-300>|bigger|smaller    Scale in percent (steps of 10)
sysmon position <corner>               top-left, top-right, bottom-left,
                                       bottom-right, top, bottom
sysmon offset <x> <y>                  Distance in pixels from that corner
sysmon glass on|off                    Translucent backdrop
sysmon lock on|off                     Click-through: no dragging, no buttons
sysmon monitor <name>|auto             Monitor to show on (see hyprctl monitors)
sysmon disk <path>                     Filesystem to measure (default /)
sysmon interval <500-10000>            Refresh time in milliseconds
sysmon config [--json]                 Print every setting
sysmon reset                           Restore the defaults
sysmon help
```

Run a setting without a value to print it (`sysmon size` prints `100`).
Changes apply at once to the running widget. A wrong value is refused with a
message and exit code 1.

Examples:

```bash
sysmon layer overlay && sysmon lock on     # always visible, clicks pass through
sysmon style strip && sysmon position bottom
sysmon size bigger
sysmon monitor DP-1
```

## Desktop vs overlay

- **desktop** puts the widget on Hyprland's *bottom* layer: above the
  wallpaper, below every window. You see it on any workspace with free
  desktop space.
- **overlay** puts it on the *overlay* layer: above every window, fullscreen
  ones included, on every workspace. Combine it with `sysmon lock on` so it
  never gets in the way of clicks.

In both modes the widget never takes keyboard focus, and it stays clear of the
Omarchy bar's reserved space.

## Settings file

Settings live in `~/.config/sysmon/sysmon.conf`, one `key=value` per line.
You can edit it by hand; the widget reloads it at once. Invalid lines are
ignored and keep their default.

## Notes

- Colors come from `~/.local/state/omarchy/current/theme/colors.toml`
  (`accent`, `foreground`, `light_foreground`, `muted`, `yellow`, `red`,
  `darker_background`, `mode`), and corners follow Hyprland's
  `decoration:rounding`.
- `glass on` draws a translucent panel. Hyprland also blurs what is behind it
  when blur is enabled (`decoration:blur:enabled`, as Omarchy's glassy styles
  do); sysmon does not change that setting.
- CPU use counts I/O wait as idle, like `top`. Memory used is
  `MemTotal − MemAvailable`. Disk numbers match `df`.
- Only one widget runs per session.

## Uninstall

```bash
./uninstall.sh
```

This stops the widget and removes the package and the Hyprland config. Your
settings in `~/.config/sysmon/` are kept.

## Development

```bash
bin/build      # qmake6 + make into build/sysmon
bin/test       # unit tests, offscreen
bin/install    # build and install the package with makepkg -fsi
```

Requirements: Omarchy with the Lua Hyprland config (Hyprland 0.56 or newer),
`qt6-base`, `qt6-declarative`, `qt6-wayland`, `layer-shell-qt`.
