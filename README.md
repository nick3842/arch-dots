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

### Useful `setup.sh` Flags
- `./setup.sh --skip-packages` — password-free refresh: link configs, apply the last theme (Fjord on first use), set shell and Git defaults and connect installed Tern and OMP. Skips package installation, system services, the boot greeter and development downloads.
- `./setup.sh --skip-dev` — install Hyprland + desktop plumbing only (skip `yay`, `mise` runtimes, `oh-my-pi`, `tern`, CLI installers).

---

## Keybinds (Starter)

| Keys | Action |
| :--- | :--- |
| `Super + Return` | Open `tern` if installed, otherwise `foot` |
| `Super + B` | Chromium |
| `Super + E` | Thunar or Neovim file browser |
| `Super + Shift + arrows` | Move window |
| `Super + Shift + Return` | Open `foot` (fallback terminal) |
| `Super + Space` | App launcher (`rofi`) |
| `Super + Shift + V` | Search session clipboard history and copy a selection |
| `Super + Shift + C` | Copy the color under the pointer |
| `Super + Shift + A` | Select a region and annotate it in Swappy |
| `Super + ,` | Settings, including clearing clipboard history |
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

---

## Synced Themes (Omarchy `colors.toml` Compatible)

Drop any community `omarchy-*-theme` repository (or your own folder containing `colors.toml` and optional `backgrounds/`) into `~/.config/themes/<name>/`:

```bash
git clone https://github.com/<user>/omarchy-<name>-theme ~/.config/themes/<name>
theme-set <name>
```

Or press `Super + T` to switch between Fjord, Ember, Slate and any additional themes. Neovim keeps its own colorscheme.

For OMP, select `arch-dots` with `omp config set theme.dark arch-dots`. In Tern, use Settings → Appearance → Follow omp. Both then use the desktop palette, including the terminal ANSI colors.

Chromium picks up the palette and a dimmed desktop wallpaper on new tabs after a full quit and relaunch. The local theme has no scripts or browsing permissions. If `chromium-flags.conf` already loads other extensions, that setting takes precedence.

Thunar and other GTK apps use the selected palette with Papirus icons. Reopen libadwaita apps and `btop` after changing themes. Existing GTK 4 user styles and `btop` settings are preserved.

To sync another app later, add a `*.tpl` file to `config/themes/templates/` and run `theme-set <name>`.

---

## Remaining Manual Steps After First Boot

1. **Neovim:** Full setup clones [lazyvim-config](https://github.com/nick3842/lazyvim-config) only if `~/.config/nvim` is absent. Authenticate locally with `gh auth login` and `gh auth setup-git` before starting Neovim to fetch private plugins. No credentials are included here.
2. **Antigravity Desktop:** Download the Linux ARM64 build from `https://antigravity.google`.
3. **Codex Desktop:** Download the Arch Linux ARM64 package from `https://chatgpt.com/download`.
4. **Spotify (ARM64):**
   - Full UI web app: install Chromium + ARM64 Widevine, then launch `chromium --app=https://open.spotify.com --ozone-platform=wayland`.
   - Native ARM64 TUI: `sudo pacman -S ncspot` or `cargo install spotify_player`.
5. **Email:** Launch `geary` (included; uses `gnome-keyring` for credentials). Fallbacks: `sudo pacman -S claws-mail` or `sudo pacman -S thunderbird`.
