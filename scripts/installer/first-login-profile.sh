# shellcheck shell=bash
# Temporary first-login bridge. It is replaced by the canonical profile only
# after the final payload receipt has been verified in the graphical session.
REPO=$HOME/projects/arch/arch-blueprint
[[ -f $REPO/desired/portable/bash/bash_profile ]] && . "$REPO/desired/portable/bash/bash_profile"
