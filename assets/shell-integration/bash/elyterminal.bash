# ELYTerminal: load the usual startup files, report folder and title, mark prompts and commands.
# The terminal's path, for an agent hook whose daemon lost its own.
if [ -t 0 ] && [ -z "${ELYT_TTY-}" ] && ELYT_TTY=$(tty); then
  builtin export ELYT_TTY
fi
if [ -n "${ELY_BASH_LOGIN-}" ]; then
  builtin unset ELY_BASH_LOGIN
  [ -r /etc/profile ] && builtin source /etc/profile
  for _ely_file in ~/.bash_profile ~/.bash_login ~/.profile; do
    if [ -r "$_ely_file" ]; then
      builtin source "$_ely_file"
      break
    fi
  done
  builtin unset _ely_file
else
  [ -r ~/.bashrc ] && builtin source ~/.bashrc
fi
_ely_ran=
_ely_n=0
_ely_ps0=
if (( BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 404 )); then
  # PS0 runs in the shell, so its subscript can note that a command ran.
  _ely_ps0='${_ely_note[_ely_ran=1]-}\e]133;C\a'
fi
_ely_prompt() {
  builtin local ret=$? LC_ALL=C char url= i title
  if [ -n "$_ely_ran" ]; then
    builtin printf '\e]133;D;%s\a' "$ret"
    _ely_ran=
  fi
  [ -n "$_ely_ps0" ] || _ely_d=([1]=$'\e]133;D;'"$ret"$'\a')
  for (( i = 0; i < ${#PWD}; i++ )); do
    char=${PWD:i:1}
    case $char in
      [[:cntrl:]]|%) builtin printf -v char '%%%02X' "'$char" ;;
    esac
    url+=$char
  done
  title=${PWD##*/}
  builtin printf '\e]7;file://%s\a\e]2;%s\a' "$url" "${title//[[:cntrl:]]/}"
  builtin return $ret
}
# A bash built without readline prints the prompt's \[ and \] markers as themselves.
_ely_open='\[' _ely_close='\]'
if [[ $- == *i* ]] && ! builtin bind -l >/dev/null 2>&1; then
  _ely_open= _ely_close=
  builtin printf 'ELYTerminal: this bash has no line editor, so the prompt is marked without \[ and \]\n' >&2
fi
# Last, after anything that sets PS1 or PS0.
_ely_mark() {
  if [[ $PS1 != *'\e]133;A'* ]]; then
    if [ -z "$_ely_ps0" ] && builtin shopt -q promptvars; then
      # bash 3.2 has no PS0; \#, the command number, moves once a command ran.
      PS1="${_ely_open}\${_ely_d[_ely_n && \# != _ely_n]-}\${_ely_note[_ely_n = \#]-}\e]133;A\a${_ely_close}${PS1}${_ely_open}\e]133;B\a${_ely_close}"
    else
      PS1="${_ely_open}\e]133;A\a${_ely_close}${PS1}${_ely_open}\e]133;B\a${_ely_close}"
    fi
  fi
  if [ -n "$_ely_ps0" ] && builtin shopt -q promptvars && [[ ${PS0-} != *"$_ely_ps0"* ]]; then
    PS0=$_ely_ps0${PS0-}
  fi
}
PROMPT_COMMAND="_ely_prompt${PROMPT_COMMAND:+;$PROMPT_COMMAND};_ely_mark"
# PS0 and the prompt mark a command only through expansions, which promptvars turns on.
builtin shopt -q promptvars || builtin printf 'ELYTerminal: bash marks no command while promptvars is off (shopt -s promptvars)\n' >&2
