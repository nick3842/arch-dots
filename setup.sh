#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SKIP_PACKAGES=false
SKIP_DEV=false

for arg in "$@"; do
  case "$arg" in
    --skip-packages) SKIP_PACKAGES=true; SKIP_DEV=true ;;
    --skip-dev) SKIP_DEV=true ;;
    -h|--help)
      echo "Usage: ./setup.sh [--skip-packages] [--skip-dev]"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

if [[ "${EUID}" -eq 0 ]]; then
  echo "Run ./setup.sh as your regular user (not root). It will call sudo when needed." >&2
  exit 1
fi

if ! $SKIP_PACKAGES && ! command -v pacman >/dev/null 2>&1; then
  echo "pacman not found. Run this on Arch Linux ARM (Aurora Alarm), or pass --skip-packages to test linking." >&2
  exit 1
fi

log() {
  printf '\n\033[1;36m==> %s\033[0m\n' "$1"
}

link_path() {
  local src="$1"
  local dst="$2"
  mkdir -p "$(dirname "$dst")"
  if [[ -L "$dst" ]]; then
    rm "$dst"
  elif [[ -e "$dst" ]]; then
    local backup="${dst}.bak.$(date +%Y%m%d%H%M%S)"
    echo "Backing up existing $dst -> $backup"
    mv "$dst" "$backup"
  fi
  ln -s "$src" "$dst"
}

ensure_line() {
  local line="$1"
  local file="$2"
  touch "$file"
  grep -Fqx "$line" "$file" || printf '\n%s\n' "$line" >> "$file"
}

# 1. Core Arch packages (Hyprland + M1 Pro plumbing + core utilities)
if ! $SKIP_PACKAGES; then
  log "Updating system and installing core packages"
  sudo pacman -Syu --noconfirm
  sudo pacman -S --needed --noconfirm \
    base-devel git bash-completion curl wget unzip jq python python-gobject gdk-pixbuf2 gtk4 libadwaita \
    wayland libxkbcommon dbus mesa adwaita-fonts \
    hyprland xdg-desktop-portal-hyprland xdg-desktop-portal-gtk \
    hyprpolkitagent hyprlock hypridle hyprpaper \
    greetd greetd-tuigreet greetd-regreet sway \
    waybar mako meson ninja wayland-protocols foot chromium thunar xorg-xwayland xdg-utils power-profiles-daemon \
    wl-clipboard grim slurp file ffmpeg poppler pacman-contrib \
    brightnessctl playerctl pamixer pavucontrol wireplumber networkmanager \
    bluez bluez-utils gnome-keyring libsecret \
    neovim ripgrep fd fzf btop geary fish fastfetch \
    ttf-jetbrains-mono-nerd noto-fonts noto-fonts-emoji
  "$REPO_DIR/bin/install-desktop"
  "$REPO_DIR/bin/install-mako-hover"
fi

# 2. Link scripts and dotfiles
log "Linking bin scripts and ~/.config files"
for tool in theme-set theme-picker desktop-menu spotify-web clipboard-history desktop-power desktop-startup; do
  link_path "$REPO_DIR/bin/$tool" "$HOME/.local/bin/$tool"
done
for app in settings calendar control spotlight clipboard overview power preferences updates weather; do
  link_path "$REPO_DIR/config/settings/arch-settings" "$HOME/.local/bin/arch-$app"
  entry="org.archdots.${app^}.desktop"
  link_path "$REPO_DIR/config/settings/$entry" "$HOME/.local/share/applications/$entry"
done
link_path "$REPO_DIR/config/spotify/spotify-web.desktop" "$HOME/.local/share/applications/spotify-web.desktop"
link_path "$REPO_DIR/config/settings/arch-settings" "$HOME/.local/bin/arch-preview"
"$REPO_DIR/bin/install-quick-look"
for unit in desktop-clipboard.service desktop-clipboard-expire.{service,timer} desktop-power.{service,timer}; do
  link_path "$REPO_DIR/config/systemd/user/$unit" "$HOME/.config/systemd/user/$unit"
done
if [[ -n ${DBUS_SESSION_BUS_ADDRESS:-} ]]; then
  systemctl --user daemon-reload
fi
link_path "$REPO_DIR/config/xdg-terminals.list" "$HOME/.config/xdg-terminals.list"
link_path "$REPO_DIR/config/xdg-desktop-portal/hyprland-portals.conf" "$HOME/.config/xdg-desktop-portal/hyprland-portals.conf"

# Hyprland
for f in hyprland.lua hypridle.conf hyprlock.conf hyprpaper.conf; do
  link_path "$REPO_DIR/config/hypr/$f" "$HOME/.config/hypr/$f"
done

# Waybar, Rofi, Foot
link_path "$REPO_DIR/config/waybar/config.jsonc" "$HOME/.config/waybar/config.jsonc"
link_path "$REPO_DIR/config/waybar/style.css" "$HOME/.config/waybar/style.css"
link_path "$HOME/.local/state/themes/current/rofi.rasi" "$HOME/.config/rofi/config.rasi"
link_path "$REPO_DIR/config/foot/foot.ini" "$HOME/.config/foot/foot.ini"

# Theme templates & starter theme (leaves ~/.config/themes/ open for extra cloned themes)
link_path "$REPO_DIR/config/themes/templates" "$HOME/.config/themes/templates"
link_path "$REPO_DIR/config/themes/slate" "$HOME/.config/themes/slate"
link_path "$REPO_DIR/config/themes/ember" "$HOME/.config/themes/ember"
link_path "$REPO_DIR/config/themes/fjord" "$HOME/.config/themes/fjord"

# Wire live-generated theme files into app config locations
mkdir -p "$HOME/.local/state/themes/current"
link_path "$HOME/.local/state/themes/current/waybar.css" "$HOME/.config/waybar/colors.css"
link_path "$HOME/.local/state/themes/current/mako.conf" "$HOME/.config/mako/config"
link_path "$HOME/.local/state/themes/current/btop.theme" "$HOME/.config/btop/themes/synced.theme"
if [[ ! -e "$HOME/.config/btop/btop.conf" ]]; then
  printf 'color_theme = "synced"\\n' > "$HOME/.config/btop/btop.conf"
fi
# libadwaita ignores named GTK themes. Leave existing user CSS intact.
if [[ ! -e "$HOME/.config/gtk-4.0/gtk.css" && ! -L "$HOME/.config/gtk-4.0/gtk.css" ]]; then
  link_path "$HOME/.local/state/themes/current/adwaita.css" "$HOME/.config/gtk-4.0/gtk.css"
fi

# 3. Keep local shell customizations and Git identity outside this repository.
link_path "$REPO_DIR/config/fish/arch-dots.fish" "$HOME/.config/fish/conf.d/arch-dots.fish"
link_path "$HOME/.local/state/themes/current/fastfetch.jsonc" "$HOME/.config/fastfetch/config.jsonc"
log "Configuring Fish, Bash and Git defaults"
export PATH="$HOME/.local/bin:$HOME/.bun/bin:$PATH"
link_path "$REPO_DIR/config/bash/interactive.bash" "$HOME/.config/bash/arch-dots.bash"
ensure_line 'source "$HOME/.config/bash/arch-dots.bash"' "$HOME/.bashrc"
for setting in init.defaultBranch=main core.editor=nvim fetch.prune=true; do
  key=${setting%%=*}
  git config --global --get "$key" >/dev/null || git config --global "$key" "${setting#*=}"
done
if [[ -f "$HOME/.zshrc" ]]; then
  ensure_line 'export PATH="$HOME/.local/bin:$PATH"' "$HOME/.zshrc"
  ensure_line 'command -v mise >/dev/null 2>&1 && eval "$(mise activate zsh)"' "$HOME/.zshrc"
fi

# 4. Apply initial theme so all sourced theme files exist before first Hyprland boot
theme=fjord
if [[ -s "$HOME/.local/state/themes/current/name" ]]; then
  theme=$(<"$HOME/.local/state/themes/current/name")
fi
log "Applying theme ($theme)"
"$HOME/.local/bin/theme-set" "$theme"

# 5. Configure greetd + system services
if ! $SKIP_PACKAGES; then
  log "Configuring greetd (ReGreet -> Hyprland) and enabling services"
  "$REPO_DIR/bin/install-login"
  sudo systemctl enable greetd bluetooth NetworkManager
  sudo systemctl start bluetooth NetworkManager || true
  if [[ $(getent passwd "$(id -un)" | cut -d: -f7) != */fish ]]; then
    sudo chsh -s /usr/bin/fish "$(id -un)"
  fi
fi

# 6. Dev & AI tooling (mise runtimes, oh-my-pi, tern, Antigravity CLI, Codex CLI, yay)
if ! $SKIP_DEV; then
  if ! command -v mise >/dev/null 2>&1; then
    curl -fsSL https://mise.run | sh
  fi
  log "Installing Node, Bun, Go, Rust, GitHub CLI and oh-my-pi"
  mise use -g node@lts bun@latest go@latest rust@latest gh@latest
  if ! command -v omp >/dev/null 2>&1; then
    mise exec -- bun install -g @oh-my-pi/pi-coding-agent
  fi
  if [[ ! -e "$HOME/.config/nvim" && ! -L "$HOME/.config/nvim" ]]; then
    git clone https://github.com/nick3842/lazyvim-config.git "$HOME/.config/nvim"
  fi

  if ! command -v yay >/dev/null 2>&1 && command -v pacman >/dev/null 2>&1; then
    log "Building yay (AUR helper) natively for aarch64"
    sudo pacman -S --needed --noconfirm go
    (
      build_dir=$(mktemp -d)
      trap 'rm -rf "$build_dir"' EXIT
      git clone https://aur.archlinux.org/yay.git "$build_dir"
      cd "$build_dir"
      makepkg -si --noconfirm
    )
  fi

  if ! command -v tern >/dev/null 2>&1; then
    log "Installing tern (stencil-hq/tern)"
    curl -fsSL https://stencil.so/tern.sh | sh || echo "Note: tern install failed; retry manually with: curl -fsSL https://stencil.so/tern.sh | sh"
  fi

  if ! command -v antigravity >/dev/null 2>&1 && ! command -v agy >/dev/null 2>&1; then
    log "Installing Antigravity CLI"
    curl -fsSL https://antigravity.google/cli/install.sh | bash || echo "Note: Antigravity CLI install failed; retry manually."
  fi

  if ! command -v codex >/dev/null 2>&1; then
    log "Installing Codex CLI"
    curl -fsSL https://chatgpt.com/codex/install.sh | sh || echo "Note: Codex CLI install failed; retry manually."
  fi
fi

if ! $SKIP_PACKAGES; then
  log "Building Slint desktop apps"
  if ! command -v cargo >/dev/null; then
    sudo pacman -S --needed --noconfirm rust
  fi
  "$REPO_DIR/bin/install-settings"
fi

# Tern can keep a session daemon across a login-shell change. Select Fish
# directly for new shells, without overwriting an explicit local preference.
if command -v fish >/dev/null && command -v tern >/dev/null; then
  settings="${TERN_CONFIG_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/tern}/settings.json"
  mkdir -p "$(dirname "$settings")"
  if [[ ! -e "$settings" ]]; then
    printf '%s\n' '{"shell":"/usr/bin/fish"}' > "$settings"
  elif jq -e 'type == "object" and .shell == null' "$settings" >/dev/null; then
    updated=$(jq '.shell = "/usr/bin/fish"' "$settings")
    printf '%s\n' "$updated" > "$settings"
  fi
fi

# Derive associations from the installed Tern version, not a copy of mimeapps.list.
tern_entry="$HOME/.local/share/applications/so.stencil.tern.open.desktop"
if [[ -f "$tern_entry" ]]; then
  mkdir -p "$HOME/.config/xfce4"
  helpers="$HOME/.config/xfce4/helpers.rc"
  if [[ ! -f "$helpers" ]] || ! grep -q '^TerminalEmulator=' "$helpers"; then
    ensure_line 'TerminalEmulator=so.stencil.tern' "$helpers"
  fi
  while IFS= read -r mime; do
    [[ -z "$mime" ]] || gio mime "$mime" so.stencil.tern.open.desktop >/dev/null
  done < <(sed -n 's/^MimeType=//p' "$tern_entry" | tr ';' '\n')
fi
if command -v omp >/dev/null 2>&1; then
  omp config set theme.dark arch-dots
fi

log "Setup complete!"
if $SKIP_PACKAGES; then exit 0; fi
cat <<'EOF'
Next steps:
  1. Authenticate GitHub locally for private Neovim plugins before launching nvim.
  2. Download desktop apps (Linux ARM64):
     - Antigravity Desktop: https://antigravity.google
     - Codex Desktop:       https://chatgpt.com/download
  3. Spotify (ARM64):
     - Install ARM64 Widevine, then launch Spotify from Spotlight. Fully quit and reopen it after component registration.
     - Or native TUI: sudo pacman -S ncspot
  4. Reboot into Hyprland: sudo reboot
EOF
