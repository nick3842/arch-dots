# arch-dots

Lean **Hyprland + Omarchy-compatible synced theming** dotfiles and bootstrap script for **Aurora Silicon (`Aurora Alarm` Minimal Shell)** on an M1 Pro MacBook Pro.

## Quick Start (First Boot on Aurora Alarm)

```bash
sudo pacman -S --needed git
git clone https://github.com/nick3842/arch-dots.git ~/arch-dots
cd ~/arch-dots
./setup.sh
```

Reboot when finished—`greetd` + `tuigreet` will launch straight into Hyprland with the `slate` theme active.

### Useful `setup.sh` Flags
- `./setup.sh --skip-packages` — only re-link configs and re-apply the current theme.
- `./setup.sh --skip-dev` — install Hyprland + desktop plumbing only (skip `yay`, `mise` runtimes, `oh-my-pi`, `tern`, CLI installers).

---

## Keybinds (Starter)

| Keys | Action |
| :--- | :--- |
| `Super + Return` | Open `tern` |
| `Super + Shift + Return` | Open `foot` (fallback terminal) |
| `Super + Space` | App launcher (`fuzzel`) |
| `Super + T` | Live theme picker (`theme-picker`) |
| `Super + Q` | Close active window |
| `Super + F` | Toggle fullscreen |
| `Super + Shift + S` | Region screenshot to clipboard |
| `Super + H/J/K/L` | Focus left/down/up/right |
| `Super + 1..5` | Switch workspace |
| `Super + Shift + 1..5` | Move window to workspace |
| `Super + Shift + L` | Lock screen (`hyprlock`) |
| `Super + Shift + E` | Exit Hyprland |

MacBook volume, display brightness, keyboard backlight, and media keys are pre-bound.

---

## Synced Themes (Omarchy `colors.toml` Compatible)

Drop any community `omarchy-*-theme` repository (or your own folder containing `colors.toml` and optional `backgrounds/`) into `~/.config/themes/<name>/`:

```bash
git clone https://github.com/<user>/omarchy-<name>-theme ~/.config/themes/<name>
theme-set <name>
```

Or press `Super + T` to switch themes interactively via `fuzzel`. Your Neovim config (`~/.config/nvim`) is intentionally left untouched.

To sync another app later, add a `*.tpl` file to `config/themes/templates/` and run `theme-set <name>`.

---

## Remaining Manual Steps After First Boot

1. **Neovim:** Clone your existing Neovim config into `~/.config/nvim`.
2. **Antigravity Desktop:** Download the Linux ARM64 build from `https://antigravity.google`.
3. **Codex Desktop:** Download the Arch Linux ARM64 package from `https://chatgpt.com/download`.
4. **Spotify (ARM64):**
   - Full UI web app: install Chromium + ARM64 Widevine, then launch `chromium --app=https://open.spotify.com --ozone-platform=wayland`.
   - Native ARM64 TUI: `sudo pacman -S ncspot` or `cargo install spotify_player`.
5. **Email:** Launch `geary` (included; uses `gnome-keyring` for credentials). Fallbacks: `sudo pacman -S claws-mail` or `sudo pacman -S thunderbird`.
