-- sysmon: system monitor widget for Omarchy / Hyprland.
--
-- Installed by widgets/sysmon/install.sh as ~/.config/hypr/sysmon.lua and
-- loaded from ~/.config/hypr/bindings.lua with require("hypr.sysmon").
--
-- Super + Ctrl + M shows or hides the widget. Every other setting is a
-- command: run `sysmon help` for the list.

-- Start the widget with the session. A reload does not fire this again, and
-- the widget refuses to run twice anyway.
o.exec_on_start("sysmon daemon")

-- The widget is a layer surface named "sysmon". It appears without the
-- compositor's slide or fade, like the Omarchy bar.
hl.layer_rule({ match = { namespace = "^sysmon$" }, no_anim = true, animation = "none" })

-- With `sysmon glass on`, blur what is behind the translucent panel. Fully
-- transparent pixels are left alone. Blur shows only while Hyprland blur is
-- enabled (decoration:blur:enabled, as the Omarchy glassy styles do).
hl.layer_rule({ match = { namespace = "^sysmon$" }, blur = true, ignore_alpha = 0.3 })

o.bind("SUPER + CTRL + M", "Toggle system monitor widget", "sysmon toggle")
