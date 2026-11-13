# TODO: `terminai focus`, so another program can show one session

A menu-bar companion (CodeIsland) reads agent hooks and shows one card per running
agent. Clicking a card should land on the session that agent runs in. Ghostty, iTerm2,
WezTerm, kitty and Terminal.app all expose a way to do that. TermiNai cannot: it has no
URL scheme, no AppleScript dictionary, and `terminai hook` only writes into the app, so
the click can raise the window and nothing more.

This is the work that closes that gap. The upstream ask lives beside this file in
`terminai-focus-request.md`; this file is how the feature gets built.

## What already exists

Worth not rebuilding:

- **A session has a pid and a place.** `TerminalView::pid()` (`src/term/view.rs:195`),
  and the session list's order is the `SelectSession(index)` order
  (`src/workspace/sessions.rs:102`; `src/mission.rs` cards carry the same place).
- **"Show this session and raise the app" is written.** A notification's click does
  exactly it at `src/workspace/events.rs:210`: `cx.activate(true);
  window.activate_window(); self.select(index, window, cx)`. Mission Control's `Pick`
  calls the same `select`. Focus is a matter of reaching this call from outside.
- **There is no IPC.** The only outside-to-inside channel is bytes: the hook writes
  OSC 7501 to the session's tty (`src/agents/hook.rs`, `tty()`), and the app parses it
  off that session's pty (`src/term/status.rs`). A useful precedent, the wrong shape for
  a request that wants an answer.
- **The tty path is not recorded.** `TERMINAI_TTY` exists only because the shell hook
  exports `$TTY` (`shell-integration/zsh/hooks.zsh`); `src/term/unix.rs:83` deliberately
  strips it before a child starts. The pty's own slave path is known to the OS
  (`tcgetpgrp` is already used at `src/term/pty.rs:200`), not to Rust.
- **The 500-line rule bites.** `src/workspace/sessions.rs` is at 495 lines. New code goes
  in a new module, not there.

## Decision: a control socket, not an OSC command

A unix socket at `$TMPDIR/terminai-control-<uid>/control.sock` (folder 0700, socket
0600, the folder built like `state_dir()` in `src/agents/hook.rs`). One JSON line in,
one JSON line out. Reasons:

- **The caller has to know whether it worked.** CodeIsland falls back to raising the app
  when focus fails, and it can only do that if failure is reported. An OSC written into
  a pty cannot be acked without writing escape bytes back into the program's output.
- **`list` is half the value.** Resolving "which session is tty `/dev/ttys004`" is only
  safe when the app also says what is still open; a stale tty number is otherwise
  indistinguishable from a live one.
- **No bytes into a foreign terminal.** If a click ever carries a tty that belongs to
  another app, an OSC would be parsed by that app. A socket write fails cleanly instead.

**Fallback plan**, if a socket is rejected as too much surface: register OSC 7502 the
way 7501 is registered, and have `focus --tty` write it to that tty. Identity becomes
implicit (the pty that received it is the session), the code is smaller, and the cost is
that the CLI can only report "written", never "shown". Plan B, not plan A.

## Tasks

### 1. Record each session's tty

- [x] In `src/term/pty.rs`, alongside the pty's construction, read the slave path once
      (`libc::ptsname` on the master fd, or `rustix`'s equivalent) and keep it as
      `Option<String>` on `Pty` (or on `TerminalView` beside `pid()`).
- [x] Expose it as `TerminalView::tty()` for the resolver.
- [x] Log it next to `app: session {pid} opens in {cwd}`, so a debug log answers
      "what tty is that session" without a debugger.
- [x] Sessions opened before this change have no tty. Resolution must treat "unknown" as
      a miss, not as "any session will do"; a restart fills the table.

### 2. The control socket

- [x] New module `src/focus/` (`mod.rs`, `server.rs`, `request.rs`), which keeps
      `sessions.rs` under the line limit.
- [x] Bind in `app::start` (or right after `app::open`), on a `std::thread` — the gpui
      main thread must never block on `accept`.
- [x] Request shape: `{"tty": "/dev/ttys004", "pid": 4711, "folder": "/x/y"}`, every
      field optional, at least one required.
- [x] Reply shape: `{"ok": true, "index": 2}` or
      `{"ok": false, "why": "no-session" | "no-tty" | "bad-json"}`. One line, `\n`
      terminated, then close.
- [x] Bind failure (`EADDRINUSE` from a crashed instance): unlink the stale socket and
      retry once; if it is still held, log and run without control rather than kill the
      other instance.
- [x] Remove the socket on quit (`src/workspace/quit.rs`).
- [x] Keep the listener honest about permissions: 0700 folder, 0600 socket, no symlink
      following — the hook's `state_dir()`/`private()` already do this dance.

### 3. Getting the request to the window

- [x] The listener thread parses a request and sends it over a
      `futures::channel::mpsc` handle held by the app; a `cx.spawn` task in `Workspace`
      awaits it. `src/term/herdr/unix.rs` is the template for socket work off the main
      thread.
- [x] Handling happens on the main thread, because `select` needs `&mut Window`.
- [x] Reply with the result of the resolution, so the CLI can exit honestly.
- [x] Coalesce: a second request for the session already shown still replies `ok`, it
      just activates.

### 4. The CLI

- [x] In `src/main.rs`, match `focus` beside `hook`, before `env_logger` and before any
      window: `terminai focus --tty <path> [--pid <pid>] [--folder <dir>]`, and
      `terminai list [--json]`.
- [x] Never fall through to the GUI. No socket means exit 2, not a new window.
- [x] Timeout on the reply (250 ms is plenty for a local socket; give up at 1 s) so a
      hung app cannot wedge the caller's click handler.
- [x] Print nothing on success; one line to stderr on failure, because the caller shows
      its own message.

### 5. Resolution rules

- [x] `tty` exact match first. With `pid` given, confirm the session still owns that pty
      (`tcgetpgrp` on the master, already in `src/term/pty.rs:200`) so a recycled
      `/dev/ttysNNN` cannot focus a stranger.
- [x] `pid` alone: exact session pid, else the nearest ancestor session (the agent is a
      descendant of the session's shell).
- [x] `folder` alone: only when exactly one session matches. Two sessions in one folder
      is a `no-session` refusal, never a guess.
- [x] Anything ambiguous is a refusal. A wrong jump is worse than no jump.

### 6. Tests

- [x] `src/focus/tests.rs`: request parsing (bad JSON, no fields, unknown field), and
      resolution against a table of fake sessions — tty hit, tty miss, a pid guard that
      rejects a recycled tty, a folder that is ambiguous.
- [x] `tests/focus.rs` (integration, in the style of `tests/hook_umask.rs`): run the
      built binary against a stub listener in a temp folder and assert exit codes 0/1/2
      and the JSON it writes; run it with no socket and assert 2 without a window.
- [x] Manual: `examples/shot` is the only way to prove the visible half — three
      sessions, `focus` the third, the screenshot shows it in front and the others
      dimmed.

### 7. Docs

- [x] A `TASKS.md` entry (next free `Q`/`T` number) pointing here, and a line in
      `tasks/acceptance.md` if this counts as a PRD line.
- [x] One paragraph in `README.md` under the agent/tooling section: the CLI exists, and
      what it promises.
- [x] Record the socket path and the protocol in `AGENTS.md` where the hook's OSC is
      described, so the next outside channel is not invented a second time.

## Exit codes

| Code | Meaning | CodeIsland behaviour |
| --- | --- | --- |
| 0 | That session is shown and the app is in front | nothing more |
| 1 | No such session (or ambiguous) | raise the app instead |
| 2 | No app listening, or the reply timed out | raise the app instead |
| 3 | Malformed request (a bug in the caller) | log, raise the app |

## Acceptance

- [x] Three sessions in one window; `terminai focus --tty <one of them>` puts it in front
      with the cursor in it, and exits 0. Shown on the installed app with five sessions on
      `/dev/ttys006`–`/dev/ttys010`: `--tty /dev/ttys009` and `--pid 18491` exited 0, a tty
      no session held exited 1, and a folder two sessions share refused.
- [x] The same command with a tty that belongs to no session exits 1 and changes nothing.
- [x] The same command with TermiNai closed exits 2 and opens no window.
- [x] A session closed a moment ago, whose tty number has been reused, is refused by the
      pid guard rather than focused. Unit tests: `focus::tests`.
- [x] Two sessions in the same folder: `--folder` refuses; `--tty` still works. Unit
      tests: `focus::tests`.
- [x] `terminai list --json | jq '.[].tty'` names every open session once.

## Not in scope

- Typing into the session, reading its screen, or sending keys. Focus only.
- tmux and Zellij panes: those are their own `select-pane` / `go-to-tab-name` calls, made
  by the caller before this one, exactly as CodeIsland does today.
- Reordering `settings.json` or the session list: a focus never changes the order the
  user arranged.
- A URL scheme. If the socket lands, `terminai://focus?tty=…` can be a ten-line shim
  over the same resolver, worth adding only when something needs `open`.

## Afterwards, on the CodeIsland side

Do not start this before the CLI ships.

- [x] `TerminalActivator`'s TermiNai branch calls the CLI with `session.ttyPath` and
      `session.cliPid`, and falls back to the current app-level raise on a non-zero exit.
      Applied in CodeIsland from `target/codeisland/terminai-focus.patch` (this Mac's sandbox
      keeps that repository read-only here), and `swift test --filter TermiNaiSupportTests`
      passes.
- [x] Add `TERMINAI_TTY` to `HookIntake.environmentKeys`, so sessions whose hook daemon
      lost its terminal still come back with a tty. TermiNai now exports it for every
      program (`src/term/unix.rs`); CodeIsland's half is in the patch this file names.
- [x] Test: TermiNai is a known terminal, and the branch passes the tty through.
      `Tests/CodeIslandTests/TermiNaiSupportTests.swift` carries the four argument cases and
      runs green beside the three that were there.


## Built

- `src/focus`: `request` (the line, the resolver over a `Seat` table and the system's answers), `server` (the socket, its thread, the ask channel to the window), `client` (`terminai focus`, its exit codes), `tests` (14 cases), `server::tests` (privacy, bad-json, silence, a live socket left alone, a stale one replaced).
- `tests/focus.rs`: the built binary against a stub listener, exits 0/1/2/3 for a jump, the line it sends, and the list as lines and as JSON.
- `src/workspace/focus.rs`: `Workspace::focus_request`, which lists the seats or shows one.
- `Pty` records its slave (`ptsname`), `TerminalView::tty()` names it, and the pty's log line carries it.
- End to end on the installed pair, 2026-11-13: a Claude Code session opened inside TermiNai reported `termApp` `terminai`, `termBundleId` `com.zacharyzhang.terminai` and `ttyPath` `/dev/ttys015` to CodeIsland; the window was moved to `ttys012` with `focus --tty`, the card was clicked, and the window showed `ttys015` again. Two fixes came out of that run: the pty now names this app in `__CFBundleIdentifier`, or a session started from another terminal reports that terminal, and `focus` grew `list`, as the upstream ask puts it.
- Shown live on macOS: under a temp `HOME`, `focus` and `list --json` named the session on `/dev/ttys010` and `focus --tty /dev/ttys010` exited 0 with `focus: session 1 shown from outside`; on the installed app with five sessions, `list --json` named each, `--tty` and `--pid` exited 0, a tty nobody held exited 1, and a folder two sessions share refused. A tty no session held exits 1, and with no app running the call exits 2 — a stale socket beside it reads `Connection refused`. The 14 pty tests of `term::pty` and the 4 shell tests fail on this machine only because its sandbox refuses a pty; the same run outside it opened one.
