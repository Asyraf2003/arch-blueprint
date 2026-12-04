[[ $- != *i* ]] && return
export PATH="$HOME/bin:$HOME/.local/bin:/usr/local/bin:/usr/bin"
umask 077
PS1='[\u@\h \W]\$ '
