# TermiNai: load the usual startup files, report folder and title, mark prompts and commands.
# The terminal's path, for an agent hook whose daemon lost its own.
if [ -t 0 ] && [ -z "${TERMINAI_TTY-}" ] && TERMINAI_TTY=$(tty); then
  builtin export TERMINAI_TTY
fi
if [ -n "${TERMINAI_BASH_LOGIN-}" ]; then
  builtin unset TERMINAI_BASH_LOGIN
  [ -r /etc/profile ] && builtin source /etc/profile
  for _terminai_file in ~/.bash_profile ~/.bash_login ~/.profile; do
    if [ -r "$_terminai_file" ]; then
      builtin source "$_terminai_file"
      break
    fi
  done
  builtin unset _terminai_file
else
  [ -r ~/.bashrc ] && builtin source ~/.bashrc
fi
_terminai_ran=
_terminai_n=0
_terminai_ps0=
if (( BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 404 )); then
  # PS0 runs in the shell, so its subscript can note that a command ran.
  _terminai_ps0='${_terminai_note[_terminai_ran=1]-}\e]133;C\a'
fi
_terminai_prompt() {
  builtin local ret=$? LC_ALL=C char url= i title
  if [ -n "$_terminai_ran" ]; then
    builtin printf '\e]133;D;%s\a' "$ret"
    _terminai_ran=
  fi
  [ -n "$_terminai_ps0" ] || _terminai_d=([1]=$'\e]133;D;'"$ret"$'\a')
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
_terminai_open='\[' _terminai_close='\]'
if [[ $- == *i* ]] && ! builtin bind -l >/dev/null 2>&1; then
  _terminai_open= _terminai_close=
  builtin printf 'TermiNai: this bash has no line editor, so the prompt is marked without \[ and \]\n' >&2
fi
# Last, after anything that sets PS1 or PS0.
_terminai_mark() {
  if [[ $PS1 != *'\e]133;A'* ]]; then
    if [ -z "$_terminai_ps0" ] && builtin shopt -q promptvars; then
      # bash 3.2 has no PS0; \#, the command number, moves once a command ran.
      PS1="${_terminai_open}\${_terminai_d[_terminai_n && \# != _terminai_n]-}\${_terminai_note[_terminai_n = \#]-}\e]133;A\a${_terminai_close}${PS1}${_terminai_open}\e]133;B\a${_terminai_close}"
    else
      PS1="${_terminai_open}\e]133;A\a${_terminai_close}${PS1}${_terminai_open}\e]133;B\a${_terminai_close}"
    fi
  fi
  if [ -n "$_terminai_ps0" ] && builtin shopt -q promptvars && [[ ${PS0-} != *"$_terminai_ps0"* ]]; then
    PS0=$_terminai_ps0${PS0-}
  fi
}
PROMPT_COMMAND="_terminai_prompt${PROMPT_COMMAND:+;$PROMPT_COMMAND};_terminai_mark"
# PS0 and the prompt mark a command only through expansions, which promptvars turns on.
builtin shopt -q promptvars || builtin printf 'TermiNai: bash marks no command while promptvars is off (shopt -s promptvars)\n' >&2
