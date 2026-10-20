# ELYTerminal: restore ZDOTDIR, load the user's .zshenv, then the hooks.
# zsh keeps the terminal's path in $TTY, for an agent hook whose daemon lost its own.
[[ -t 0 && -z ${ELYT_TTY-} ]] && export ELYT_TTY=$TTY
if [[ -n "${ELY_ZSH_ZDOTDIR+set}" ]]; then
  ZDOTDIR=$ELY_ZSH_ZDOTDIR
  builtin unset ELY_ZSH_ZDOTDIR
else
  builtin unset ZDOTDIR
fi
[[ -r "${ZDOTDIR:-$HOME}/.zshenv" ]] && builtin source "${ZDOTDIR:-$HOME}/.zshenv"
# A system /etc/zshenv may point ZDOTDIR elsewhere before this file is read: the hooks are reachable on their own, from ~/.zshrc.
builtin source "${${(%):-%x}:A:h}/hooks.zsh"
