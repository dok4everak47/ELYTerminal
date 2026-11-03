# TermiNai: restore XDG_DATA_DIRS, report the folder, mark what this fish leaves unmarked; fish_title keeps the title.
# The terminal's path, for an agent hook whose daemon lost its own.
if isatty stdin; and not set -q TERMINAI_TTY
    set -gx TERMINAI_TTY (tty)
end
if test -n "$TERMINAI_FISH_XDG_DATA_DIRS"
    set -gx XDG_DATA_DIRS $TERMINAI_FISH_XDG_DATA_DIRS
else
    set -e XDG_DATA_DIRS
end
set -e TERMINAI_FISH_XDG_DATA_DIRS
if status is-interactive
    function _terminai_prompt --on-event fish_prompt
        printf '\e]7;file://%s\a' (string escape --style=url -- $PWD)
    end
    # fish 4.3 marks its own prompts and commands; 4.0 all but the prompt's end; older ones none.
    set -l v (string split ' ' -- (string replace -r '^(\d+)\.(\d+).*' '$1 $2' -- $version))
    if test $v[1] -lt 4
        set -g _terminai_marks A B
        function _terminai_preexec --on-event fish_preexec
            printf '\e]133;C\a'
        end
        function _terminai_postexec --on-event fish_postexec
            printf '\e]133;D;%s\a' $status
        end
    else if test $v[1] -eq 4 -a $v[2] -lt 3
        set -g _terminai_marks B
    end
    if set -q _terminai_marks
        # The user's prompt loads late and may change; the marks go around the one shown.
        function _terminai_wrap --on-event fish_prompt
            if functions -q _terminai_user_prompt; and string match -q '*_terminai_user_prompt*' -- (functions fish_prompt)
                return
            end
            functions -q _terminai_user_prompt; and functions -e _terminai_user_prompt
            functions -c fish_prompt _terminai_user_prompt
            function fish_prompt
                # First, so the user's prompt sees the command's status.
                set -l text (_terminai_user_prompt | string collect -N)
                contains A $_terminai_marks; and printf '\e]133;A\a'
                printf '%s\e]133;B\a' "$text"
            end
        end
    end
end
