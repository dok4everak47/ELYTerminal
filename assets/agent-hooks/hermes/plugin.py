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


def _tool(kwargs):
    return {
        "tool_name": kwargs.get("tool_name") or kwargs.get("tool") or "",
        "tool_input": kwargs.get("args") or kwargs.get("tool_input") or {},
    }


def _started(**kwargs):
    _report("SessionStart", {})


def _prompt(**kwargs):
    _report("UserPromptSubmit", {"prompt": kwargs.get("user_message") or ""})


def _tool_started(**kwargs):
    _report("PreToolUse", _tool(kwargs))


def _tool_done(**kwargs):
    _report("PostToolUse", _tool(kwargs))


def _approval(command="", description="", **kwargs):
    _report("PermissionRequest", {
        "tool_name": "approval",
        "tool_input": {"command": command or description},
    })


def _input(kind="", prompt="", **kwargs):
    asked = "permission_prompt" if kind in ("approval", "sudo") else "elicitation_dialog"
    _report("Notification", {"notification_type": asked, "message": prompt})


def _ended(failed=False, interrupted=False, **kwargs):
    _report("StopFailure" if failed or interrupted else "Stop", {})


def _reset(**kwargs):
    _report("SessionEnd", {})


def register(ctx):
    ctx.register_hook("on_session_start", _started)
    ctx.register_hook("pre_llm_call", _prompt)
    ctx.register_hook("pre_tool_call", _tool_started)
    ctx.register_hook("post_tool_call", _tool_done)
    ctx.register_hook("pre_approval_request", _approval)
    ctx.register_hook("on_human_input_request", _input)
    ctx.register_hook("on_session_end", _ended)
    ctx.register_hook("on_session_reset", _reset)
