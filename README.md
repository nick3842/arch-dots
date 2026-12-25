# arch-dots

Lean **Hyprland + Omarchy-compatible synced theming** dotfiles and bootstrap script for **Aurora Silicon (`Aurora Alarm` Minimal Shell)** on an M1 Pro MacBook Pro.

## Quick Start (First Boot on Aurora Alarm)

```bash
sudo pacman -S --needed git
git clone https://github.com/nick3842/arch-dots.git ~/arch-dots
cd ~/arch-dots
./setup.sh
```

Reboot when finished. ReGreet opens Hyprland after authentication. The login screen uses the Fjord wallpaper and a system copy of the selected palette. Run `~/arch-dots/bin/install-login` after a theme change to refresh that copy, or add `--restore` to return to your previous greeter. Hyprlock follows theme changes automatically.

Full setup selects Fish as the login shell; `--skip-packages` only links configuration. Fish loads mise, keeps local binaries, Bun and Cargo on PATH, and uses Neovim as the editor. Run `ff` for Fastfetch. To skip the greeting, run `set -Ux ARCH_DOTS_QUIET 1` in Fish; undo with `set -eU ARCH_DOTS_QUIET`. Use `chsh -s /bin/bash` to switch back at next login.

Hover over a notification to expand it and pause its timeout. Scroll inside long messages, then move away to collapse them. Full setup builds the hover-enabled Mako for your user only. To rebuild, run `bin/install-mako-hover` followed by `systemctl --user restart mako` when no notifications are pending.

The notification center shows active notifications, recent Mako history and the next four events through tomorrow from selected GNOME calendars. Choose **Connect Google Calendar**, add Google in Online Accounts, and enable Calendars. **Clear** hides earlier messages in this panel for the session without deleting Mako history. The bell toggle silences banners.

The desktop apps and hardware-key overlays share one Rust and Slint executable. They start on demand, follow the current theme and exit when closed. Full setup builds them automatically. To update an existing installation, run `bin/install-settings` and `./setup.sh --skip-packages` to refresh the launchers and desktop entries. Quick Look needs `file`, `ffmpeg` and `poppler`; quit and reopen Thunar to load the shortcut.

### Useful `setup.sh` Flags
- `./setup.sh --skip-packages` — password-free refresh: link configs, apply the last theme (Fjord on first use), set shell and Git defaults and connect installed Tern and OMP. Skips package installation, system services, the boot greeter and development downloads.
- `./setup.sh --skip-dev` — install Hyprland + desktop plumbing only (skip `yay`, `mise` runtimes, `oh-my-pi`, `tern`, CLI installers).

---

## Keybinds (Starter)

| Keys | Action |
| :--- | :--- |
| `Super + Return` | Open a new Tern window (falls back to Foot) |
| `Super + N` | Toggle the notification center (also click the clock; right-click opens Calendar) |
| `Super + B` | Chromium |
| `Super + E` | Thunar or Neovim file browser |
| `Super + Shift + arrows` | Move window |
| `Super + Shift + Return` | Open `foot` (fallback terminal) |
| `Super + Space` | Spotlight — applications, files, windows and calculations |
| `Super + O` | Window overview across workspaces; arrows to select, Enter to focus |
| `Space` in Thunar | Quick Look for images, text, PDFs and silent video frames; arrows to navigate |
| `Super + A` | Calendar (also right-click the clock) |
| `Super + C` | Control Center (also click the battery; right-click for Battery settings) |
| `Super + Shift + V` | Search session clipboard history and copy a selection |
| `Super + Shift + C` | Copy the color under the pointer |
| `Super + Shift + A` | Select a region and annotate it in Swappy |
| `Super + ,` | System Settings (also in Spotlight) |
| `Super + Escape` | Lock, suspend, log out, restart or power off |
| `Super + T` | Live theme picker (`theme-picker`) |
| `Super + D` | Show desktop / return to previous workspace |
| `Super + Q` | Close active window |
| `Super + F` | Toggle maximized window with gaps and Waybar |
| `Super + Shift + S` | Region screenshot to clipboard |
| `Super + H/J/K/L` | Focus left/down/up/right |
| `Super + 1..9, 0` | Switch workspace |
| `Super + Shift + 1..9, 0` | Move window to workspace |
| `Super + Shift + L` | Lock screen (`hyprlock`) |
| `Super + Shift + E` | Exit Hyprland |

Caps Lock acts as Ctrl. Repeat starts after 250 ms at 40 keys/second. MacBook volume, display brightness, keyboard backlight, and media keys are pre-bound.

In **Spotlight**, type an app name, `/` followed by a filename to search Home, `12 * 8` or `10 km to mi`. Main apps outrank related preferences; local launch counts break ties. `Tab` switches between apps, files, windows and clipboard history. `Enter` opens a result or copies a calculation. `Ctrl + Enter` copies a file path or app name. `define apple` followed by Enter looks up the word at dictionaryapi.dev.

**Clipboard** previews images and holds up to 100 entries for the session. `Ctrl + P` pins or unpins an entry. Unpinned entries expire after 24 hours. Volume, mic mute and both brightness controls show a brief overlay.

**Weather** shows the next 24 hours by default. Pick a forecast day to see hourly temperatures and precipitation chances, then scroll or use the arrow keys. `L` changes city, `U` switches units and `F5` refreshes. Waybar shows the temperature beside the battery; click it to open Weather. Waybar, Calendar and Notification Center share your chosen city, units and cached Open-Meteo forecast.

Open **System Settings** and use `Ctrl + F` to search. Hyprland changes apply immediately and persist in `~/.config/hypr/preferences.conf`, separate from the checked-in defaults. Windows → Restore defaults resets layout, keyboard, trackpad and scale together. Appearance remembers a wallpaper per palette; keep the chosen image in place. Storage includes clipboard history cleanup.

- **Shortcuts** edits Super bindings in `~/.config/hypr/shortcuts.conf`.
- **Battery → Power Management** lists background windows. Optionally switch profiles or use 60 Hz on battery and 120 Hz on AC.
- **System** opens Flatpak permissions, login applications and Update Manager. Arch and Flatpak checks run on opening; **Check AUR** sends foreign package names to the AUR. Installation requires confirmation in the terminal.

---

## Synced Themes (Omarchy `colors.toml` Compatible)

Drop any community `omarchy-*-theme` repository (or your own folder containing `colors.toml` and optional `backgrounds/`) into `~/.config/themes/<name>/`:

```bash
git clone https://github.com/<user>/omarchy-<name>-theme ~/.config/themes/<name>
theme-set <name>
```

Or press `Super + T` to switch between Fjord, Ember, Slate and any additional themes. Neovim keeps its own colorscheme.

For OMP, select `arch-dots` with `omp config set theme.dark arch-dots`. In Tern, use Settings → Appearance → Follow omp. Both then use the desktop palette, including the terminal ANSI colors.

Tern uses `/usr/bin/fish` for new shells unless you chose another shell in Settings → General → Shell. Existing panes keep their running programs.

Chromium picks up the palette and a dimmed desktop wallpaper on new tabs after a full quit and relaunch. The local theme has no scripts or browsing permissions. If `chromium-flags.conf` already loads other extensions, that setting takes precedence.

Thunar and other GTK apps use the selected palette with Papirus icons. Reopen libadwaita apps and `btop` after changing themes. Existing GTK 4 user styles and `btop` settings are preserved.

To sync another app later, add a `*.tpl` file to `config/themes/templates/` and run `theme-set <name>`.

---

## Remaining Manual Steps After First Boot

1. **Neovim:** Full setup clones [lazyvim-config](https://github.com/nick3842/lazyvim-config) only if `~/.config/nvim` is absent. Authenticate locally with `gh auth login` and `gh auth setup-git` before starting Neovim to fetch private plugins. No credentials are included here.
2. **Antigravity Desktop:** Download the Linux ARM64 build from `https://antigravity.google`.
3. **Codex Desktop:** Download the Arch Linux ARM64 package from `https://chatgpt.com/download`.
4. **Spotify (ARM64):**
   - On Aurora with the Asahi repository, install `sudo pacman -S --needed asahi-alarm/widevine`. Start Spotify from Spotlight. Fully quit the app and reopen it after Chromium registers Widevine or after changing palettes. Its separate profile keeps sign-in data outside the repo, and its CSS applies only to `open.spotify.com`.
   - In short tiles, the player stays below the scrolling library. Below 740 px wide the standard player moves transport controls to a second row.
   - Native ARM64 TUI: `sudo pacman -S ncspot` or `cargo install spotify_player`.
5. **Email:** Launch `geary` (included; uses `gnome-keyring` for credentials). Fallbacks: `sudo pacman -S claws-mail` or `sudo pacman -S thunderbird`.
