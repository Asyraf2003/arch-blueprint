# Guest is a single local TTY -> Xorg session. Exiting Openbox logs out the TTY.
export PATH="$HOME/bin:$HOME/.local/bin:/usr/local/bin:/usr/bin"
export TMPDIR="$HOME/.cache/tmp"
umask 077
if [[ -z ${DISPLAY:-} && $(tty) == /dev/tty* ]]; then
    exec startx -- -nolisten tcp
fi
