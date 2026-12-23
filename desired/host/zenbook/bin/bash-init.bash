#
# ~/.bashrc
#

# If not running interactively, don't do anything
[[ $- != *i* ]] && return

alias ls='ls --color=auto'
alias grep='grep --color=auto'
PS1='\u@\h:\w\$ '

# Instant one-line status header on interactive terminal open (Super+Enter)
if [[ -t 1 && -x "$HOME/.local/bin/blueprint" ]]; then
    __bp_tty=$(tty 2>/dev/null || true)
    if [[ -n "$__bp_tty" && "${BLUEPRINT_BANNER_TTY:-}" != "$__bp_tty" ]]; then
        export BLUEPRINT_BANNER_TTY="$__bp_tty"
        "$HOME/.local/bin/blueprint" banner 2>/dev/null || true
    fi
    unset __bp_tty
fi

export PATH="$HOME/bin:$PATH"

# >>> Codex installer >>>
export PATH="$HOME/.local/bin:$PATH"
# <<< Codex installer <<<
command -v zoxide >/dev/null 2>&1 && eval "$(zoxide init bash)"
command -v fzf >/dev/null 2>&1 && eval "$(fzf --bash)"

# GCR SSH agent
export SSH_AUTH_SOCK="$XDG_RUNTIME_DIR/ssh-agent.socket"

export NVM_DIR="$HOME/projects/development/nvm"
[ -s "$NVM_DIR/nvm.sh" ] && \. "$NVM_DIR/nvm.sh"  # This loads nvm
[ -s "$NVM_DIR/bash_completion" ] && \. "$NVM_DIR/bash_completion"  # This loads nvm bash_completion

# Personal Arch maintenance dispatcher
update() {
    case "${1:-}" in
        pc)
            shift
            "$HOME/bin/update-pc" "$@"
            ;;
        *)
            echo 'Usage: update pc [update-pc options]' >&2
            return 2
            ;;
    esac
}

alias date='LC_TIME=id_ID.UTF-8 date +"%H:%M:%S %Z %A %d %B %Y"'

# github-audit-command-wrapper-v1
# Use `git DD MM - DD MM` for a read-only GitHub report;
# all regular git commands are passed unchanged to system git.
git() {
  if [[ $# -eq 5 && "$1" =~ ^[0-9]{1,2}$ && "$2" =~ ^[0-9]{1,2}$ && "$3" == - && "$4" =~ ^[0-9]{1,2}$ && "$5" =~ ^[0-9]{1,2}$ ]]; then
    "$HOME/.local/bin/github-audit" "$@"
  else
    command git "$@"
  fi
}

# ASYRAFCLI NVIM HELP
nvim() {
    if [[ $# -eq 1 && $1 == help ]]; then
        "$HOME/bin/nvim-help" | less -R
    else
        command nvim "$@"
    fi
}

# Canonical developer toolchains; compatibility links serve older applications.
export GOPATH="$HOME/projects/development/go"
export GOBIN="$GOPATH/bin"
export GOMODCACHE="$GOPATH/pkg/mod"
export PATH="$GOBIN:$PATH"

# Universal AI account & workspace switcher wrappers.
# Keeps Codex's home-launched ~/projects working root and preserves Claude's native ~/.local/bin updater.
codex() {
    if [[ -x "$HOME/bin/codex" ]]; then
        "$HOME/bin/codex" "$@"
    elif [[ $PWD == "$HOME" ]]; then
        command codex --sandbox workspace-write --cd "$HOME/projects" "$@"
    else
        command codex "$@"
    fi
}

claude() {
    if [[ -x "$HOME/bin/claude" ]]; then
        "$HOME/bin/claude" "$@"
    else
        command claude "$@"
    fi
}
