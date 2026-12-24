# Sourced by interactive Bash shells.
[[ $- == *i* ]] || return
case ":$PATH:" in
  *":$HOME/.local/bin:"*) ;;
  *) export PATH="$HOME/.local/bin:$PATH" ;;
esac

export EDITOR=nvim VISUAL=nvim
[[ -e /etc/localtime ]] || export TZ=America/Chicago
HISTCONTROL=ignoreboth
HISTSIZE=10000
HISTFILESIZE=20000
shopt -s histappend checkwinsize
alias ll='ls -lah'
alias gs='git status -sb'
alias gd='git diff'
alias v='nvim'
[[ -r /usr/share/bash-completion/completions/git ]] && source /usr/share/bash-completion/completions/git

command -v mise >/dev/null 2>&1 && eval "$(mise activate bash)"
case ":$PATH:" in
  *":$HOME/.bun/bin:"*) ;;
  *) export PATH="$HOME/.bun/bin:$PATH" ;;
esac
