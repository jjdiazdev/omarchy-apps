# VozClip (`vozclip`)

Hold-to-talk voice dictation for Omarchy. Hold **Super + D**, speak, and
release: the text, transcribed by [Deepgram](https://deepgram.com) Nova-3, is
typed into the window you were in. It works well for talking to terminal
agents such as Claude Code.

- While you speak, a translucent veil shows a "voice band" that reacts to
  your voice and takes the colours of your Omarchy theme.
- When you release, recording continues for 300 ms (so your last word is not
  cut) while the overlay closes; the text arrives about half a second later.
- **Dictation language:** English by default; switch to Spanish at any time
  with `vozclip language es`.
- **Command mode** (on by default): lowercase first letter and no final
  period. A newline is never typed and Enter is never pressed.
- Everything else is configured from the terminal: API key, dictation
  language, settings, history, diagnostics, and the Hyprland shortcut.

## Keys

| Key | Action |
| --- | --- |
| Hold Super + D | Record while held |
| Release Super + D | Finish: the text is typed into the previous window |
| Space / Enter (overlay open) | Finish |
| Esc (overlay open) | Cancel: nothing is sent |

If you switch windows before the text arrives, or turn off automatic typing,
the text is copied to the clipboard and a notification tells you.

## Requirements

- Omarchy with the Lua Hyprland config (Hyprland 0.56 or newer). Check that
  `~/.config/hypr/hyprland.lua` exists; if not, run `omarchy update` first.
- An x86_64 machine with a microphone.
- A [Deepgram](https://deepgram.com) API key (Deepgram offers free credit
  for new accounts).
- Internet access for `pacman` to fetch the dependencies. Runtime:
  `webkit2gtk-4.1 gtk3 wl-clipboard wtype gnome-keyring libnotify
  pipewire-alsa`. Build: `base-devel git rust nodejs npm`. Omarchy already
  ships most of them.

## Install

Run these from a terminal inside your Hyprland session (Super + Enter), not
from a tool without a terminal, because `sudo` and the API key prompt need
your input:

```bash
git clone <URL-of-this-repo> ~/Work/omarchy-apps
cd ~/Work/omarchy-apps/vozclip
./install.sh
```

Without git, copy the `vozclip` folder to the other machine (USB, LocalSend,
`scp`) and run `./install.sh` from inside it.

`install.sh` does the following:

1. Checks that this is an Omarchy system with the Lua Hyprland config.
2. Installs `base-devel` and `git` with `pacman --needed`, and makes sure a
   recent stable Rust toolchain is available (it uses `rust` or `rustup` if
   one is installed, otherwise it installs `rustup`).
3. Builds the app from source and installs it as the `vozclip` package with
   `makepkg -fsi`, which also installs the remaining dependencies. The first
   build takes a few minutes.
4. Runs `vozclip setup --yes`, which adds three marked blocks to your
   Hyprland config: the Super + D shortcut in `bindings.lua`, the overlay
   window rule in `looknfeel.lua`, and the autostart in `autostart.lua`. A
   backup of each file is saved first in `~/.local/state/vozclip/backups/`.
   The changes work at once, without reloading Hyprland.
5. Starts the background process and, if no API key is stored yet, asks for
   your Deepgram API key (input is hidden).
6. Runs `vozclip doctor` to confirm that everything is ready.

The first time a key is stored, the system may ask for a password for the
new `vozclip` keyring: leave it empty, so the key is available right after
login.

Then hold **Super + D**, say something, and release.

### Manual install

If you prefer to run each step yourself:

```bash
sudo pacman -S --needed base-devel git rustup
rustup default stable
cd vozclip/pkgbuild && makepkg -fsi && cd ..
vozclip key set      # paste your Deepgram API key (input is hidden)
vozclip setup        # pick the dictation language, review and apply the Hyprland changes
vozclip doctor       # everything should be ✔
```

`vozclip setup` shows every line it will add and asks before changing any
file. `vozclip setup --print` only shows them.

## Dictation language

English is the default. Change it at any time:

```bash
vozclip language        # show it: "Dictation language: English (en)"
vozclip language es     # dictate in Spanish
vozclip language en     # back to English
```

`vozclip status` and `vozclip doctor` also show the current language. The
change applies to the next dictation.

## Settings

```bash
vozclip config list                 # every setting, its value and range
vozclip config set <key> <value>
vozclip config reset [<key>]
```

| Key | Default | What it does |
| --- | --- | --- |
| `language` | `en` | Dictation language: `en` (English) or `es` (Spanish) |
| `commandMode` | `true` | Lowercase first letter and no final period |
| `autoInsert` | `true` | Type the text; with `false`, copy it to the clipboard |
| `insertDelayMs` | `200` | Wait before typing (0-1000 ms) |
| `stopTailMs` | `300` | Keep recording after you release, so the last word is not cut (0-1000 ms) |
| `maxDurationS` | `180` | Maximum dictation length (10-600 s) |
| `inputDevice` | `default` | Microphone (see `vozclip devices`) |
| `overlayOpacity` | `default` | Veil opacity (0.2-0.9) or the theme's |
| `historyLimit` | `50` | Dictations kept (0 = no history) |
| `vocabulary` | (empty) | Extra key terms for Deepgram, for example `"Hyprland, Omarchy, VozClip"` |

Settings live in `~/.config/vozclip/settings.json`.

## History

```bash
vozclip history list -n 10
vozclip history show 1        # 1 is the newest
vozclip history copy 1        # to the clipboard
vozclip history delete 3
vozclip history clear
```

The history stays on your machine (`~/.local/share/vozclip/history.json`).

## Update

Pull the new version and run the installer again. It rebuilds the package,
restarts the background process, and refreshes the Hyprland blocks (your
settings and API key are kept):

```bash
cd ~/Work/omarchy-apps && git pull
cd vozclip && ./install.sh
```

## Uninstall

```bash
cd ~/Work/omarchy-apps/vozclip
./uninstall.sh
```

It stops the background process, removes the three Hyprland blocks (backups
are kept in `~/.local/state/vozclip/backups/`), and removes the package. Your
settings, history and API key are kept; to delete them too:

```bash
rm -rf ~/.config/vozclip ~/.local/share/vozclip ~/.local/state/vozclip
secret-tool clear service vozclip username deepgram-api-key
```

## Troubleshooting

Always start with `vozclip doctor`: it says what is missing and how to fix
it.

| Problem | Fix |
| --- | --- |
| "Set up your Deepgram API key" | `vozclip key set` |
| "Deepgram rejected your API key" | Create a new key in Deepgram and run `vozclip key set` again |
| The shortcut does nothing | `vozclip doctor`; if the shortcut is missing, `vozclip setup` |
| "SUPER + D is already bound" | Remove that binding from your Hyprland config and run `vozclip setup` again |
| The text goes to the clipboard | You switched windows, or `autoInsert` is `false` |
| The transcript is in the wrong language | `vozclip language es` (or `en`) |
| The last word is cut | Raise the tail: `vozclip config set stopTailMs 400` |
| "No speech detected" | Move closer to the microphone; check `vozclip devices` |
| The keyring is locked | Unlock it (gnome-keyring) and try again |
| "Could not read the system keyring" | Another app damaged a password-less keyring. `vozclip doctor` says which one; restore a copy of `~/.local/share/keyrings` or check `journalctl --user -b \| grep keyring` |

Technical log (it never contains the key or the dictated text):
`~/.local/state/vozclip/logs/daemon.log`.

## Privacy

- The API key is stored only in the system keyring (Secret Service), in its
  own `vozclip` collection.
- Recordings are deleted after each dictation.
- Logs never contain the key, the dictated text, window titles or clipboard
  contents.
- No telemetry and no servers of its own: audio only goes to
  `api.deepgram.com`.

## How it works

- `vozclip daemon` runs in the background (started at login by the autostart
  block). It owns the overlay window, the microphone and the Deepgram client.
- The Super + D shortcut is a hold binding: pressing runs `vozclip start`,
  releasing runs `vozclip stop`. Both talk to the daemon over
  `$XDG_RUNTIME_DIR/vozclip.sock`.
- Audio is recorded at 16 kHz mono, silence is trimmed, and the clip is sent
  to Deepgram Nova-3. The text is typed with `wtype` into the window that was
  active when you pressed the shortcut, or copied with `wl-copy`.
- Every command except `daemon` runs without a display, so the CLI works from
  any terminal or over SSH.

### Commands

```
vozclip key set | status | test | delete | migrate   manage the API key
vozclip language [en|es]                             show or set the dictation language
vozclip config list | get | set | reset | path       settings
vozclip history list | show | copy | delete | clear  history
vozclip devices                                      available microphones
vozclip doctor                                       diagnostics with the fix for each problem
vozclip setup [--language en|es] [--print] [--remove] [--yes]
                                                     dictation language and Hyprland integration
vozclip status | quit                                status / stop the background process
vozclip start | stop | toggle | cancel               triggers (used by the shortcut)
vozclip daemon                                       run the background process
```

Full help: `vozclip --help` and `vozclip <command> --help`.

## Development

```bash
npm ci
make verify                    # tsc, eslint, vitest, rustfmt, clippy, cargo test
cd src-tauri && cargo run -- daemon
```

## Files

```
install.sh / uninstall.sh   one-step install and removal
pkgbuild/                   Arch package (PKGBUILD, install messages)
src-tauri/                  Rust: CLI, daemon, audio, Deepgram, keyring, Hyprland setup, tests
src/overlay/                TypeScript overlay (voice band), with Vitest tests
dictation.html              overlay page
packaging/                  desktop entry and icons
Makefile                    build, verify, install
```

## License

MIT. See [LICENSE](LICENSE).
