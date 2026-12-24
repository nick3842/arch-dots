# Keep tools available to login shells and Fish commands launched by the desktop.
fish_add_path --global --path $HOME/.local/bin $HOME/.bun/bin $HOME/.local/share/mise/shims $HOME/.cargo/bin
set -gx EDITOR nvim
set -gx VISUAL nvim
if not test -e /etc/localtime
    set -gx TZ America/Chicago
end
status is-interactive; or return

# A running terminal daemon may still export the previous login shell.
set -gx SHELL (status fish-path)

# Tern leaves an explicit Tab binding alone at the first prompt.
if test "$TERM_PROGRAM" = tern
    bind tab complete
end

if command -q mise
    mise activate fish | source
end
alias ll 'ls -lah'
alias gs 'git status -sb'
alias gd 'git diff'
alias v nvim
alias ff fastfetch

# Read data, not shell code, from the selected desktop theme.
function __arch_dots_palette --on-event fish_prompt
    set -l file $HOME/.local/state/themes/current/fish.colors
    test -r $file; or return
    read -l accent fg faint select error string_color path_color option < $file; or return
    set -g fish_color_normal $fg
    set -g fish_color_command $accent --bold
    set -g fish_color_param $fg
    set -g fish_color_error $error
    set -g fish_color_quote $string_color
    set -g fish_color_operator $path_color
    set -g fish_color_option $option
    set -g fish_color_comment $faint
    set -g fish_color_autosuggestion $faint
    set -g fish_color_cwd $accent
    set -g fish_color_selection --background=$select
    set -g fish_pager_color_prefix $accent --bold
    set -g fish_pager_color_selected_background --background=$select
end

function fish_prompt
    set -l last_status $status
    set_color --bold $fish_color_cwd
    printf '%s' (prompt_pwd --dir-length=2)
    set_color normal
    set_color $fish_color_operator
    fish_git_prompt '  %s'
    if test $last_status -ne 0
        set_color $fish_color_error
        printf '  %s' $last_status
    else
        set_color $fish_color_cwd
    end
    printf ' ❯ '
    set_color normal
end

function fish_greeting
    if isatty stdout; and not set -q ARCH_DOTS_QUIET; and command -q fastfetch
        fastfetch
    end
end
