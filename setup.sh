#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SKIP_PACKAGES=false
SKIP_DEV=false

for arg in "$@"; do
  case "$arg" in
    --skip-packages) SKIP_PACKAGES=true ;;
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
    base-devel git curl wget unzip jq python \
    hyprland xdg-desktop-portal-hyprland xdg-desktop-portal-gtk \
    hyprpolkitagent hyprlock hypridle hyprpaper \
    greetd greetd-tuigreet \
    waybar mako fuzzel foot \
    wl-clipboard grim slurp \
    brightnessctl playerctl pamixer pavucontrol \
    networkmanager bluez bluez-utils gnome-keyring libsecret \
    neovim ripgrep fd fzf btop mise geary \
    ttf-jetbrains-mono-nerd noto-fonts noto-fonts-emoji
fi

# 2. Link scripts and dotfiles
log "Linking bin scripts and ~/.config files"
chmod +x "$REPO_DIR/bin/theme-set" "$REPO_DIR/bin/theme-picker"
link_path "$REPO_DIR/bin/theme-set" "$HOME/.local/bin/theme-set"
link_path "$REPO_DIR/bin/theme-picker" "$HOME/.local/bin/theme-picker"

# Hyprland
for f in hyprland.conf hypridle.conf hyprlock.conf hyprpaper.conf; do
  link_path "$REPO_DIR/config/hypr/$f" "$HOME/.config/hypr/$f"
done

# Waybar, Fuzzel, Foot
link_path "$REPO_DIR/config/waybar/config.jsonc" "$HOME/.config/waybar/config.jsonc"
link_path "$REPO_DIR/config/waybar/style.css" "$HOME/.config/waybar/style.css"
link_path "$REPO_DIR/config/fuzzel/fuzzel.ini" "$HOME/.config/fuzzel/fuzzel.ini"
link_path "$REPO_DIR/config/foot/foot.ini" "$HOME/.config/foot/foot.ini"

# Theme templates & starter theme (leaves ~/.config/themes/ open for extra cloned themes)
link_path "$REPO_DIR/config/themes/templates" "$HOME/.config/themes/templates"
link_path "$REPO_DIR/config/themes/slate" "$HOME/.config/themes/slate"

# Wire live-generated theme files into app config locations
mkdir -p "$HOME/.local/state/themes/current"
link_path "$HOME/.local/state/themes/current/waybar.css" "$HOME/.config/waybar/colors.css"
link_path "$HOME/.local/state/themes/current/mako.conf" "$HOME/.config/mako/config"
link_path "$HOME/.local/state/themes/current/btop.theme" "$HOME/.config/btop/themes/synced.theme"

# 3. Shell PATH & mise activation
log "Configuring shell PATH and mise activation"
export PATH="$HOME/.local/bin:$PATH"
ensure_line 'export PATH="$HOME/.local/bin:$PATH"' "$HOME/.bashrc"
ensure_line 'command -v mise >/dev/null 2>&1 && eval "$(mise activate bash)"' "$HOME/.bashrc"
if [[ -f "$HOME/.zshrc" ]]; then
  ensure_line 'export PATH="$HOME/.local/bin:$PATH"' "$HOME/.zshrc"
  ensure_line 'command -v mise >/dev/null 2>&1 && eval "$(mise activate zsh)"' "$HOME/.zshrc"
fi

# 4. Apply initial theme so all sourced theme files exist before first Hyprland boot
log "Applying starter theme (slate)"
"$HOME/.local/bin/theme-set" slate

# 5. Configure greetd + system services
if ! $SKIP_PACKAGES; then
  log "Configuring greetd (tuigreet -> Hyprland) and enabling services"
  HYPR_CMD="Hyprland"
  if command -v start-hyprland >/dev/null 2>&1; then
    HYPR_CMD="start-hyprland"
  fi

  sudo tee /etc/greetd/config.toml >/dev/null <<EOF
[terminal]
vt = 1

[default_session]
command = "tuigreet --time --remember --cmd ${HYPR_CMD}"
user = "greeter"
EOF

  sudo systemctl enable greetd bluetooth NetworkManager
  sudo systemctl start bluetooth NetworkManager || true
fi

# 6. Dev & AI tooling (mise runtimes, oh-my-pi, tern, Antigravity CLI, Codex CLI, yay)
if ! $SKIP_DEV; then
  if command -v mise >/dev/null 2>&1; then
    log "Installing Node, Bun, Go, Rust, and oh-my-pi via mise"
    mise use -g node@lts bun@latest go@latest rust@latest
    mise use -g oh-my-pi@latest || echo "Note: oh-my-pi via mise failed; try: bun install -g @oh-my-pi/pi-coding-agent"
    eval "$(mise activate bash)" || true
  fi

  if ! command -v yay >/dev/null 2>&1 && command -v pacman >/dev/null 2>&1; then
    log "Building yay (AUR helper) natively for aarch64"
    sudo pacman -S --needed --noconfirm go
    rm -rf /tmp/yay-build
    git clone https://aur.archlinux.org/yay.git /tmp/yay-build
    (cd /tmp/yay-build && makepkg -si --noconfirm)
    rm -rf /tmp/yay-build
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

log "Setup complete!"
cat <<'EOF'
Next steps:
  1. Clone your existing Neovim config into ~/.config/nvim
  2. Download desktop apps (Linux ARM64):
     - Antigravity Desktop: https://antigravity.google
     - Codex Desktop:       https://chatgpt.com/download
  3. Spotify (ARM64):
     - Chromium + ARM64 Widevine: chromium --app=https://open.spotify.com --ozone-platform=wayland
     - Or native TUI: sudo pacman -S ncspot
  4. Reboot into Hyprland: sudo reboot
EOF
