# Widgets

Small always-available surfaces for the Omarchy desktop. Each widget lives in
its own folder with its full source, its Hyprland config, and an `install.sh`
that builds and installs it, like the apps in the rest of this repository.

Widgets follow the current Omarchy theme, never take keyboard focus, and are
configured with terminal commands.

| Widget | Folder | What it does |
| --- | --- | --- |
| System Monitor (`sysmon`) | [`sysmon/`](sysmon/) | CPU, memory and disk use, on the desktop or above every window. Four styles, any size, any corner. Toggle with Super + Ctrl + M. |

## Install a widget

```bash
cd ~/Work/omarchy-apps/widgets/<widget>
./install.sh
```

Each widget's README lists its commands, keys, and options.
