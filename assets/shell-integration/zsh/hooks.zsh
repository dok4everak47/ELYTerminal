# TermiNai: report the folder and title, mark prompts and commands. Loading it twice adds nothing.
[[ -o interactive ]] || return 0
# An agent hook's daemon may have lost its terminal; the session's is this one.
[[ -t 0 && -z ${TERMINAI_TTY-} ]] && export TERMINAI_TTY=$TTY
if (( ${+precmd_functions} )) && (( ${precmd_functions[(I)_terminai_precmd]} )); then
  return 0
fi
_terminai_ran=
_terminai_first=1
_terminai_precmd() {
  builtin local ret=$? LC_ALL=C char url=
  if [[ -n $_terminai_ran ]]; then
    builtin printf '\e]133;D;%s\a' $ret
    _terminai_ran=
  fi
  for char in ${(s::)PWD}; do
    case $char in
      [[:cntrl:]]|%) builtin printf -v char '%%%02X' "'$char" ;;
    esac
    url+=$char
  done
  builtin printf '\e]7;file://%s\a\e]2;%s\a' "$url" "${${${PWD:t}:-/}//[[:cntrl:]]/}"
  # Themes set PS1 in later hooks: the marks go on after them, at the first prompt through sched.
  precmd_functions=(${precmd_functions:#_terminai_mark} _terminai_mark)
  if (( _terminai_first )); then
    _terminai_first=0
    [[ -o prompt_percent ]] || builtin print -ru2 'TermiNai: zsh marks no prompt while prompt_percent is off (setopt prompt_percent)'
    builtin zmodload zsh/sched && builtin sched +0 _terminai_mark $ret
  fi
  builtin return ret
}
_terminai_mark() {
  if [[ -o prompt_percent && $PS1 != *$'\e]133;A'* ]]; then
    PS1=$'%{\e]133;A\a%}'$PS1$'%{\e]133;B\a%}'
  fi
  # sched's command leaves its status for the prompt.
  builtin return ${1:-0}
}
_terminai_preexec() {
  _terminai_ran=1
  builtin printf '\e]133;C\a\e]2;%s\a' "${1//[[:cntrl:]]/}"
}
builtin autoload -Uz add-zsh-hook
add-zsh-hook precmd _terminai_precmd
add-zsh-hook precmd _terminai_mark
add-zsh-hook preexec _terminai_preexec
