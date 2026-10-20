"""Reports what Hermes is doing to ELYTerminal, its session's row."""
import json
import os
import subprocess

# The program that writes the report, put in when ELYTerminal installs this.
HOOK = @EXE@


def _report(event, payload):
    if os.environ.get("ELYT_HOOK") != "1":
        return
    try:
        subprocess.run(
            [HOOK, "hook", "hermes", event],
            input=json.dumps(payload, default=str),
            text=True,
            timeout=5,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
    except (OSError, subprocess.SubprocessError):
        pass


def _session(kwargs):
    return {
        "session_id": kwargs.get("session_id") or kwargs.get("session_key") or ""
    }


def _text(value):
    if isinstance(value, str):
        return value
    if isinstance(value, list):
        parts = []
        for part in value:
            if isinstance(part, str):
                parts.append(part)
            elif isinstance(part, dict) and isinstance(part.get("text"), str):
                parts.append(part["text"])
        return "\n".join(parts)
    return ""


def _tool(kwargs):
    return {
        "tool_name": kwargs.get("tool_name") or kwargs.get("tool") or "",
        "tool_input": kwargs.get("args") or kwargs.get("tool_input") or {},
        **_session(kwargs),
    }


def _started(**kwargs):
    _report("SessionStart", _session(kwargs))


def _prompt(**kwargs):
    _report(
        "UserPromptSubmit",
        {"prompt": _text(kwargs.get("user_message")), **_session(kwargs)},
    )


def _tool_started(**kwargs):
    _report("PreToolUse", _tool(kwargs))


def _tool_done(**kwargs):
    _report("PostToolUse", _tool(kwargs))


def _approval(command="", description="", **kwargs):
    _report(
        "PermissionRequest",
        {
            "tool_name": "approval",
            "tool_input": {"command": command or description},
            **_session(kwargs),
        },
    )


def _input(kind="", prompt="", **kwargs):
    asked = "permission_prompt" if kind in ("approval", "sudo") else "elicitation_dialog"
    _report(
        "Notification",
        {"notification_type": asked, "message": prompt, **_session(kwargs)},
    )


def _ended(failed=False, interrupted=False, **kwargs):
    _report("StopFailure" if failed or interrupted else "Stop", _session(kwargs))


def _reset(**kwargs):
    _report("SessionEnd", _session(kwargs))


def _finalized(**kwargs):
    _report("SessionEnd", _session(kwargs))


def register(ctx):
    ctx.register_hook("on_session_start", _started)
    ctx.register_hook("pre_llm_call", _prompt)
    ctx.register_hook("pre_tool_call", _tool_started)
    ctx.register_hook("post_tool_call", _tool_done)
    ctx.register_hook("pre_approval_request", _approval)
    ctx.register_hook("on_human_input_request", _input)
    ctx.register_hook("on_session_end", _ended)
    ctx.register_hook("on_session_reset", _reset)
    ctx.register_hook("on_session_finalize", _finalized)
