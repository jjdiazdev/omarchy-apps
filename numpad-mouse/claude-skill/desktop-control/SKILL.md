---
name: desktop-control
description: Operate graphical apps on the user's Omarchy/Hyprland desktop — see it through screenshots, act only with the pointer (click, select, drag, scroll) and type plain text — to carry out an instruction such as "open app X and configure Y", then report what was done. Only runs when the user invokes /desktop-control.
argument-hint: <instruction, e.g. "open OrcaSlicer and set the filament to Generic PETG">
disable-model-invocation: true
allowed-tools: Bash(~/.claude/skills/desktop-control/scripts/dc:*), Read
---

# Desktop control

Carry out this instruction on the user's desktop:

> $ARGUMENTS

You see the screen through screenshots and act through one helper, `dc`:

```
DC=~/.claude/skills/desktop-control/scripts/dc
```

Run `$DC help` once if you need the full command list.

## Only three tools

| Need | Tool |
|---|---|
| **See** the interface | `$DC shot` (+ `$DC zoom` for small text) → `Read` the image |
| **Select, highlight, change** anything | the **pointer**: `click`, `dclick`, `tclick`, `drag`, `scroll`, `move` |
| **Enter text** into a field | `$DC type "text"` |

**No keyboard shortcuts or special keys** — no Enter, Tab, Escape, BackSpace,
Ctrl+A, Ctrl+S. They do not work reliably in every app (GTK dialogs ignore them,
some shortcuts never fire) and guessing wastes time. Everything a key would do has a
pointer equivalent:

| Instead of… | Do this |
|---|---|
| Enter / confirm | click the dialog's button (OK, Open, Save, Apply) |
| Escape / cancel | click Cancel, Close, or the window's ✕ |
| Ctrl+A / replace a field | `$DC tclick` the field (selects all), or `$DC drag` across the text, then `$DC type` over the selection |
| BackSpace / delete text | select it with the pointer, then `$DC type` the new value over it |
| Tab to the next field | click the next field |
| Ctrl+S, Ctrl+O, … | use the app's menu (File → Save, …) |
| Arrow keys in lists | click the item; `$DC scroll N X Y` to reach it |

`dc` also has app-level helpers that are not keyboard input: `$DC launch <command>`
to open an app, `$DC focus <class>` and `$DC windows` to find it.

The pointer is driven by `numouse` agent mode (a Wayland virtual pointer), text by
`wtype`, screenshots by `grim`.

## Before you start

1. **Understand the goal.** If the instruction is ambiguous, or it implies something
   destructive or irreversible (deleting, overwriting, sending, buying, publishing,
   changing system or account settings), ask the user first with a short question.
   Do not guess.
2. **Prefer non-GUI routes.** If a config file, CLI, or `hyprctl` command does the job
   reliably, say so and ask whether to use it instead. The GUI path is slower and
   more fragile.
3. Run `$DC status`. If the screen is locked or the screensaver is active, stop and ask
   the user to unlock it.
4. Run `$DC start`. This turns on agent mode and shows the user a notification. The
   user can stop you at any moment with **Super + Alt + A**; if a command then fails
   with "agent mode is off", stop and report — never re-enable on your own.

## Working loop

Repeat until the goal is reached:

1. **Look:** `$DC shot` → then `Read` the PNG path it prints. Coordinates for every
   pointer command are in the space of the **last** shot (it prints the size,
   normally 1280×720).
2. **Read small text** with `$DC zoom X Y W H` (shot coordinates) and `Read` the crop.
   Zoom before clicking on small or dense controls (menus, dropdowns, checkboxes,
   tabs) to aim at the center of the target.
3. **Act — one step at a time:**
   - reach the app: `$DC launch <command>` / `$DC focus <class>` / `$DC windows`;
   - select or change: `$DC click X Y`, `$DC dclick X Y`, `$DC tclick X Y`,
     `$DC drag X1 Y1 X2 Y2`, `$DC scroll N [X Y]`, `$DC move X Y` (hover);
   - enter text: click the field, select any existing text with the pointer
     (`tclick` or `drag`), then `$DC type "text"`.
4. **Wait** when the UI needs time: `$DC wait 500` (longer after opening apps or dialogs).
5. **Verify:** take a new shot after every action that should change the screen and
   confirm it did. Never chain several clicks blind.

## Known quirks (Omarchy / Hyprland, GTK apps)

- **Submenus open on hover, not on click.** Open the dropdown, `$DC move` onto the
  parent item, wait ~1 s, then move horizontally into the submenu before clicking.
  Moving diagonally can cross another item and close the submenu.
- **Why no keys:** in GTK file dialogs `Return`, `BackSpace` and `Ctrl+A` were
  ignored while typed text arrived; OrcaSlicer's Ctrl+Alt+S did nothing. The pointer
  worked every time.
- In GTK file dialogs, typing a path starting with `/` opens the location field.
- Always `$DC zoom` on a text field after typing to confirm its content.

## Rules

- Touch only the windows the task needs. Do not read, close, or type into unrelated
  windows (chats, mail, password managers, terminals with other work).
- Never type passwords, tokens, payment data, or personal data. If a login or a
  permission prompt appears, stop and ask the user.
- Do not confirm dialogs that delete, overwrite, discard unsaved work, send, or buy
  without asking. Do not close apps that have unsaved changes.
- Budget: about 60 actions. If the same step fails 3 times, stop and explain what you
  saw instead of insisting.
- If the screen does not match what you expect (wrong app, unexpected dialog), take a
  fresh shot and re-plan; do not click "through" it.
- Mention it if something sensitive was visible on screen, but do not repeat it.

## Finish

1. **Always** run `$DC stop` at the end — also after an error or when you give up.
2. Take a final `$DC shot` and `Read` it to confirm the end state.
3. Reply to the user with:
   - **Result:** done / partly done / not done.
   - **What changed:** each setting or value, with old → new when known.
   - **Where:** app, window, menu or tab.
   - **Issues:** anything that failed, looked wrong, or needs the user (unsaved
     changes, dialogs left open, values you were unsure about).
   - The path of the final screenshot.
