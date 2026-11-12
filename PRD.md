# TermiNai PRD

A terminal for macOS and Linux. Rust, GPUI, Ely components. It draws a terminal as well as Ghostty does, shows every setting on screen, and makes no noise.

Chapters run in build order. `TASKS.md` follows them line by line.

## 1. Product

- One window. Sessions on the left, the terminal in the middle, Git or Files on the right.
- Every setting has a control in the settings window. No setting lives only in a file.
- Silent: no sound, no bell, no notifications but a session's, below, no update checks, no telemetry, no tips, no onboarding.
- Clean: no subtitle, no tagline, no logging options, no status bar, no badges that do not carry state.
- Built-in themes, each shown as a small preview, Catppuccin among them. A theme colors the terminal and the chrome.
- The window background blurs on macOS, Wayland and X11.

## 2. Foundation

- One binary crate, `terminai`, edition 2024, Rust 1.95.
- Ely from git.zacharyzhang.com by pinned rev. gpui, gpui_platform from crates.io `gpui-pre` at the exact version Ely pins.
- `alacritty_terminal` 0.26 for the grid, the parser and the pseudo-terminal, as Ely uses it.
- Logs through `log` to stderr, `RUST_LOG` sets the level. No log setting in the app.
- CI on Gitea Actions: macOS builds, tests and lints; Ubuntu builds and tests.
- Repo `TermiNai` on git.zacharyzhang.com, private until v0.1.1, public since. No credential in any file or commit.

## 3. Settings model and storage

- One JSON file, `settings.json`, in the platform config folder (`dirs::config_dir()/TermiNai`).
- Every field has a default. A missing file means defaults. A missing field means its default.
- A file that does not parse, or a value out of range, stops the start with an error naming the file and the field. The app never overwrites a file it could not read.
- Writes go to a temp file in the same folder, then rename. One writer: the app's settings entity.
- Fields: see chapter 10.

## 4. Themes

- Built in: Ely Dark, Ely Light, Catppuccin Mocha, Catppuccin Macchiato, Catppuccin Frappé, Catppuccin Latte, Tokyo Night, Dracula, Nord, Gruvbox Dark, Rosé Pine, Solarized Light, One Light, Kanagawa Wave.
- A theme holds background, foreground, cursor, cursor text, selection background and foreground, and the 16 ANSI colors. Values come from the theme's upstream files (iTerm2-Color-Schemes' Ghostty export, or Ely's palette).
- A theme maps onto Ely's `Palette` through `Theme::set_palette`, so panels, inputs and lists wear the theme.
- Dark mode: one theme, or a second theme for when the system is dark.
- On Omarchy 4 (Linux), an Omarchy theme wears Omarchy's current theme and changes with each switch. It is the default where Omarchy runs; picking another theme stops following.

## 5. Terminal engine

Ghostty is the bar for what the terminal does. TermiNai owns its engine on `alacritty_terminal`; Ely's `Terminal` is a gallery widget without mouse reporting, IME, kitty keys or style settings.

- PTY: alacritty's `tty` and event loop. The pty is wrapped so its reader passes bytes through an OSC scanner. The scanner reports the working directory and prompt marks.
- Shell integration for zsh, bash, fish and PowerShell, injected at launch as Ghostty does: each prompt sends OSC 7 and a title. A shell without integration reports nothing, and the panels say so.
- Prompt marks, OSC 133: the shell integration marks where each prompt starts (A) and ends (B), where a command starts (C), and where it ends with its exit status (D), all but C on macOS's bash 3.2, which has no hook for it; the terminal reads any program's OSC 133. Cmd-Up and Cmd-Down, and Cmd-Shift-Up and Cmd-Shift-Down, on macOS, Ctrl-Shift-Up and Ctrl-Shift-Down elsewhere, scroll to the prompt before or after the view's top, as in Ghostty.
- Program status, OSC 7501 revision 0.4: each terminal keeps the records programs report (state, id, kind, progress, app, title, msg), checked as the spec checks them; a new prompt drops working, blocked and idle records, a full reset drops them all; the terminal answers the support query with the states and kinds it takes.
- Progress, OSC 9;4: set, error, indeterminate and pause stand as the root record until a program reports OSC 7501, until a full reset.
- Notifications: OSC 9 (iTerm2), OSC 777 notify (rxvt) and OSC 99 (kitty: title and body in chunks, base64, ids, focus and report on activation, close, expiry, which ones live, and its query; `o` passes by, since a session posts only while unseen, below); ConEmu's other OSC 9 commands are no notifications.
- Inside herdr, which keeps its panes' OSC 7, the session's folder is that of herdr's focused pane, read from herdr's socket while herdr's client runs in the session, on macOS and Linux.
- Inside herdr, which passes no OSC 7501 on, herdr's agent states (idle, working, blocked, done) are the session's status records.
- Grid: colors (named, 256, truecolor, OSC 4/10/11/12), bold, dim, italic, underline (single, double, curly, dotted, dashed), strikethrough, inverse, hidden, wide characters, combining marks.
- Box drawing (U+2500–U+257F), block elements (U+2580–U+259F) and powerline shapes (U+E0B0–U+E0B7) painted as geometry, so lines and segments join across cells.
- Fonts: JetBrains Mono by default, any installed font by choice; Nerd Font icons the font lacks come from a bundled Nerd Font.
- Cursor: block, bar, underline, hollow block; blinking per setting and per DECSCUSR; hollow when the window is not focused.
- Keys: xterm encoding with modifiers, application cursor mode, Option as Alt on macOS, the kitty keyboard protocol as the program sets its flags; a key Shift makes a symbol of goes as its own key with Shift, the symbol its alternate, as Ghostty sends it, on macOS. Keypad keys type their characters, as Ghostty's do with mode 1035 on by default.
- IME: marked text drawn at the cursor; committed text sent to the program.
- Mouse: select by character, word (double press) and line (triple press); Shift extends; mouse reporting (X10, normal, button, any; SGR and UTF-8); wheel scrolls back, or reports, or sends arrows on the alternate screen.
- Clipboard: copy, paste (bracketed when asked), copy on select per setting, OSC 52 writes.
- Files dropped on the terminal type their paths, each escaped for the session's own shell and followed by a space, sent as a paste; a path not in UTF-8 or holding a control character is refused.
- Click to move: while OSC 133 says the shell reads a line, a plain click on that line moves the shell's cursor there, as Ghostty does; a shell whose prompt says `click_events`, as fish from 4.1, hears the click as a mouse report instead.
- Links: OSC 8 and plain URLs; Cmd-press (Ctrl-press off macOS) opens them. Inside herdr, while it takes the mouse, herdr opens them, web links only, as herdr does, whole where its pane wraps them, and underlines them while the key is held; with Shift the terminal opens what it sees.
- Focus reporting, title (OSC 0/2), scrollback limit per setting, find in scrollback (Ely's `FindWidget`).
- Bell: no sound. The session row marks it until the session is shown.

## 6. Main window and layout

- Ely's `ColumnShell`: sessions column, terminal column, right column. The window opens with blur when the setting is on.
- The window can show a background image behind its text, cropped to cover it and clipped to the window; the sessions and right columns and the title bar show it through their glass, and a veil of the theme's own color darkens it so the columns' text stays legible.
- The sessions column and the right column toggle, each by a button at its end of the title bar or by key, and keep their state in settings, so the window opens as it was left.
- The sessions column and the right column resize by a drag on their border toward the terminal, on macOS and Linux, from 160 to 960 pixels; the widths are kept in settings once a drag rests, so the window opens with them.
- The window opens at the size it was left at, on macOS and Linux: the size is kept in settings once it settles; a maximized or full-screen window keeps the size from before; a kept size past the screen shrinks to it; the window is no smaller than 100 by 100, the least the settings keep.
- The title shows the active session's title, and no other text.
- The pointer over the terminal is the arrow.
- A pet peeks over the window's top edge from behind it, on macOS and Linux; where no room lies above the window, at the screen's top or full screen, it stands inside at its bottom left. The pet is Ely, the icon's girl, or the nai, a round yellow critter that carries its own drawn laugh; Settings, Terminal, chooses which. Ely moves all the time, as she does in the films: she breathes, sways and blinks, and how the sessions are doing, waiting, an error, work, a finish or calm, moves her; the nai wears the one face it is drawn with whatever the mood asks, and its hops rise a little less than Ely's, so the body its drawing ends short of the edge still covers it. Nothing but the pet shows: no frame, line or shadow around it. A press pets it, and wakes Ely from a doze. A switch in Settings, Terminal, turns the pet off.
- The title bar is transparent, as Ghostty's: the window's background, opacity and blur run under it, so it wears the terminal's color.
- Every control in the title bar takes its own press on every platform, the window buttons Ely draws on Linux too.

## 7. Sessions panel

- A list of sessions. Each row: title, then the working directory, home as `~`.
- A row can be renamed: its menu's Rename… opens a field over the title, Enter or leaving it keeps the name, Escape keeps the old one, and an empty name goes back to the program's. A program's title loses the status glyphs an agent leads it with, and the user's name, else the program's, names the row, the column's header and the window.
- Hovering a row shows its chip at the row's end: open the folder in the editor, more (⋮), close (×). The editor button shows only while Settings › Terminal names an editor. A right press anywhere on the row, or the ⋮, opens its menu: Rename…, Move Up, Move Down, Tab Color (None, Blue, Green, Amber, Red, Graphite), Close Others, and Close Session. A colour draws a two-pixel bar down the row's left edge, in Ely's palette.
- A row shows the shortcut that shows its session, `⌘1` to `⌘8` and `⌘9` for its work tree's last, numbered within that work tree, while no pointer is over it.
- A hidden session that finishes shows a dot that blinks half a second lit, half dark, until it is shown; under Reduce Motion it stays lit. A working row carries a thin bar under it, a light crossing it, and a waiting row a line in the warning color.
- A row's detail line leads with how long its working, waiting or error state has lasted and the last action a program reported, then its agent, branch and line counts.
- Compact sessions, in Settings, drops each row's folder and its activity bar, so a session takes less room; the mark, title, doings and controls stay.
- New session (+ and Cmd-T), close (row's ×, Cmd-W), select (press, Cmd-1…9 within its work tree, Ctrl-Tab and Ctrl-Shift-Tab).
- A session whose program ends closes its row. The last row closing closes the window.
- The app opens with the sessions it was left with: each comes back in its folder, in its order, with the name and colour its user gave it and its pin, and the one shown before is shown again. A session whose folder is gone is not restored, and is logged; with none left, one session opens where Start in names.
- A bell in a hidden session marks its row.
- A row shows its session's status: working, with its progress where known; waiting on the user, for a permission, a question or a login; done; error; and a mark when the last command failed. Hover shows each record's program, title and message. A hidden session that starts waiting marks its row until it is shown.
- The mark is 3 by 3 dots that move: work ripples, or fills by its progress; waiting dips; a settled state draws its shape, then holds still.
- Sessions of one work tree show under a header naming its folder over its branch, one group a work tree, so two work trees of one repository stand apart; sessions sharing a folder outside Git group the same way, with no branch to name. The header says what they are doing, `1 working · 1 waiting`, how many run an agent, how far the branch leads or lags its upstream, and how many edit one file; a press folds them, and a group of one session carries its header too. A row keeps its folder, its branch, its lead on the upstream, the lines it changed and its title.
- Cmd-Alt-[ and Cmd-Alt-] (Ctrl-Alt-[ and ] off macOS) show the previous and next work tree, wrapped, and Cmd-Alt-1…9 (Ctrl-Alt-1…9 off macOS) show the work tree at that place, which its header wears; a switch shows the session that work tree showed last, else its first, and closes nothing. The header of the work tree the shown session stands in wears an accent bar.
- Claude Code, Codex and Hermes report what they are doing to their session, through hooks Settings › Terminal installs in each agent's own config and takes out again — Claude Code's and Codex's a command of their JSON, Hermes a plugin of its own: the prompt as the task, the tool they run and its argument, a permission they wait on, their end. The record feeds the row's mark and its hover, as OSC 7501 does.
- The sessions column shows its agents living, after Tellurion: an agent's row leads with a pixel critter in its agent's brand colors, its mood following what the session reports — reading, editing, running, thinking, waiting, shaking on an error, sparkling after a finish — and a session with no agent keeps its 3 by 3-dot mark.
- The column's header carries a sigil for its agent sessions: the orb at its heart, one lit slot per working agent, a middle ring blinking amber while one waits and red on an error, and a gold ring after a finish.
- System notifications on macOS and Linux: a session that starts waiting, finishes or fails, and a program's OSC 9, 777 or 99 notification, post one while the window is not active or the session is hidden, one a session every 3 seconds at most; it names the session, and a press on it shows the window and the session. On macOS only the app bundle posts them.

## 8. Right panel: Files

- A switch at the top, centered below the title bar: Git, Files.
- Files shows the active session's working directory as a tree, folders first, Git status colors on names.
- Double press: a folder opens, a file opens in the system's default app.
- It reloads when the session reports a new directory and at each prompt.

## 8a. Right panel: Blocks

- The switch also offers Blocks: the shown session's recent commands, newest first, each with its exit status, its prompt's number and how long ago it ended, from the marks OSC 133 already sends.
- A search field filters by the line typed; All and Failed switch the list; Clear drops the session's commands.
- A failed command puts a banner over the list whose Show scrolls the terminal to the prompt it was typed at.

## 8b. Right panel: Ports

- The switch also offers Ports: what of the user's is listening on TCP, `lsof`'s answer, each with its port, process and whether a container or VM forwards it.
- A press on a row opens `http://localhost:PORT`. Refresh scans again; showing the tab or a folder report while it shows reads it, a burst reading once.
- Nothing listening, or a failed scan, says so.

## 8c. Right panel: Review

- The switch also offers Review: a checkpoint at the start of every agent turn, taken when the session's state turns to working — a git tree object written through a copy of the index, so no commit, branch, ref or stash entry, and the real index untouched.
- Each checkpoint names the folder, the session's title and when it was taken; a folder keeps its last 30, and a turn where nothing changed stands in.
- A press on a checkpoint opens, fullscreen, what changed in the folder since it, as `git diff` reads it; the same viewer the Git panel wears.

## 8d. Right panel: Memory

- The switch also offers Memory: what the agents remember about the shown folder — `AGENTS.md`, `CLAUDE.md`, `CLAUDE.local.md` and `.claude/CLAUDE.md`, and Claude Code's notes under `~/.claude/projects/<folder>/memory/*.md`, one fact per file with a name/description/type header.
- Each note shows its title, kind and summary under its group's heading; a press opens the whole file in Ely's code editor, fullscreen, with Save writing it back and Close leaving it. A read of a folder since left is dropped.

## 8e. About window

- TermiNai › About TermiNai opens one About window, or brings the open one forward; it has no key, so no terminal loses one.
- It names the version and what the app is, shows six pieces in two columns and the open-source pieces each with its license, and offers Source and, for a stable version, Release notes.

## 8f. Agent Activity window

- View › Agent Activity opens one dashboard, or brings the open one forward: agent activity over time, counted from the terminal events the app already hears.
- It shows six counts — turns, commands, failed commands and bells in figures, plus folder reports and exits in the recent list — a bar chart per hour or per day, and the last twenty events with how long ago each was.
- A switch looks back 24 hours, 7 days, 30 days or all it has seen. Nothing is read from disk or sent away; the counts live in memory while the app runs.

## 8g. Right panel: Environment

- The switch also offers Environment: what the shown folder sets up, read from its files, with no tool run.
- It lists the tools eight version files and the mise/asdf config files ask for, with the version each requests and the file that named it; the first file to name a tool wins.
- It lists the names a `.envrc` or `.env` exports, never their values, and says when a folder sets nothing up. Refresh reads again; a read of a folder since left is dropped.

## 8h. Skills window

- View › Skills opens one window, or brings the open one forward: every skill installed for the agents, read from their folders, with no tool run and nothing fetched.
- It scans the home folders of five agents and the last folder's project folders for `SKILL.md`, takes each file's YAML frontmatter for its name and description, and groups them by agent, in rank order.
- A search filters by name or description; a press opens the `SKILL.md` in the system's default app; Refresh reads again. No skill is installed, updated or removed.

## 8i. Background window

- View › Background opens one window, or brings the open one forward: everything left running, read from `ps`, grouped by what it does.
- It lists agent sessions, dev servers, databases, browser automation, log followers, watchers, virtual machines and login services, each with its pid and command; the system, this app and ordinary GUI apps are left out.
- A search filters by command; Refresh reads again. Nothing is closed: the window only shows.

## 8j. Layout window

- View › Layout opens one window, or brings the open one forward: a map of the terminal window and which parts it shows.
- It shows the sessions column, the terminal and the right panel; the switches show and hide the two side parts, through the same settings the keys toggle, and every window follows.
- Reset puts both back; the standard layout. Nothing reorders: the terminal stays the centre.

## 8k. Design window

- View › Design opens one window, or brings the open one forward: the bundled themes as templates that apply as you click.
- Each card previews its theme and marks the one in use; the change goes through the same setting the Appearance page writes, so the terminal and the chrome follow at once, and every window follows.
- Reset goes back to the shipped theme. No template is added, removed or edited; the logo and the window's custom look belong to other screens.

## 8l. Local Models window

- View › Local Models opens one window, or brings the open one forward: the models this Mac has, read from ollama's own tables.
- It lists what is loaded first with its processor and how long it stays, then what is installed with its size and when it changed; a name already loaded does not show twice.
- Refresh runs `ollama list` and `ollama ps` again. Nothing is pulled, sent or deleted, and no credential is read; a missing ollama says so.

## 8m. Localhost window

- View › Localhost opens one window, or brings the open one forward: what is listening on a local port, grouped by the project it runs in.
- It reads the same listening table the Ports panel reads, then names every listening process's folder in one more `lsof`; a project shows its folder's name and path, then its servers by port, each with its command.
- A press opens `http://localhost:PORT` in the browser; Refresh reads again. Nothing is started, stopped or proxied, and no page is previewed inside the window.

## 8n. Review restore

- A checkpoint's row offers Restore: it puts the working tree back to that checkpoint, which is a change that cannot be taken back by itself.
- It asks first, naming how many files go back and how many newer files stay, with the first twelve paths. Files added since the checkpoint are never deleted, so a restore is a rewrite of the files the checkpoint holds and nothing more.
- Before it writes anything it snapshots the folder as it stands, so the state it replaced is its own checkpoint, titled Before restore. Afterwards it checks that only the newer files still differ, and says what it did or why it could not.

## 8o. Clipboard writes

- A program writes the clipboard through OSC 52; Terminal's Clipboard writes row says what that does, Allow or Ask, and Allow is the default.
- Under Ask, the write waits on Ely's `ConfirmDialog`, which names whether the clipboard or the selection is replaced and shows the first three lines of what it would hold, each cut at 120 characters, with the count of what is left out. Copy replaces it; dismissing drops the write, and a second write while one is asked is dropped and logged.
- Reads stay off: a program cannot read the clipboard through OSC 52.

## 8p. Mission Control

- View › Mission Control, or Cmd-Shift-M (Ctrl-Shift-M elsewhere), shows every session as a card over the window: what its row shows, its title, the folder's name, its task and its progress.
- The cards stand in the order that matters: what waits on you first, then what works, then what failed or ended, then what rests, then what reports nothing; one rank keeps the sessions' own order.
- A press shows that session and closes the overview; a press anywhere else closes it. Nothing is started, stopped or rearranged.

## 8q. Quick terminal

- View › Quick Terminal, or Cmd-` (Ctrl-` elsewhere), shows a panel over the top of the window holding one scratch session of its own, which no column lists and no setting keeps; the same key hides it again, and the session keeps running between openings.
- It starts in the folder Terminal's Start in names, runs the Shell setting, names the program's title in its header, and closes itself when its program ends.
- The key is the app's own, not a system-wide hotkey: it works while TermiNai is the front app, which is what GPUI offers without a new platform dependency.

## 9. Right panel: Git

- Through the `git` command line. No libgit2.
- Shows the branch, staged and unstaged changes, a commit message field and Commit, and recent commits.
- Stage and unstage a file. Press a file to see its diff in Ely's `DiffViewer`.
- Discard, which Ely's changes list draws on every unstaged and untracked row, asks first: an edit goes back to the index, a new file is deleted.
- Outside a repository it says so. A failed git command shows its error.
- It reloads at each prompt and on directory change.

## 10. Settings window

Cmd-, opens it; on Linux, which has no menu bar, so does a gear in the title bar. Categories on the left, rows on the right, each side scrolling on its own, Ely's components. Changes apply at once to every session and save.

- Appearance
  - Theme: a grid of previews; on Omarchy, the Omarchy theme first.
  - Separate dark theme: a switch; when on, a second grid for dark mode.
  - Font family: a list of installed fonts. Font size. Line height. Ligatures.
  - Cursor: style (block, bar, underline, hollow), blink, with a live preview.
  - Background opacity: a slider. Background blur: a switch.
  - Background image: a full path, with Browse; empty shows none. Restore default takes the three fields back together: no image, its opacity 100%, its veil 35%. Image opacity: a slider. Image veil: a slider, darkening the image under the columns' text.
  - Padding: horizontal and vertical.
- Terminal
  - Shell: a path; empty runs the login shell.
  - Editor: a path; empty hides the rows' editor button.
  - Start in: Home, the active session's folder, the folder of the session last closed, or the folder the app last quit in.
  - Scrollback lines.
  - Option as Alt: off, left, right, both (macOS only).
  - Copy on select.
  - Compact sessions: a switch.
  - Ely: a switch.
  - Check for updates automatically: a switch; under it what the last check found, Check now, and Download while a newer release is out.
  - Shortcuts: every shortcut, as this platform's keys, with a search.

## 11. Background blur

- macOS: gpui's `WindowBackgroundAppearance::Blurred` (NSVisualEffectView).
- Wayland: gpui's `Blurred` speaks `org_kde_kwin_blur`; TermiNai adds `ext_background_effect_v1` on the window's surface, which GNOME 51, Plasma 6.7 and Hyprland support. Hyprland honors it only while its own blur is on, which Omarchy 4.0.4 turns off.
- X11: TermiNai sets `_KDE_NET_WM_BLUR_BEHIND_REGION` (CARDINAL, 32) on the window, as Ghostty does; removes it when blur turns off.
- A compositor with neither protocol shows transparency without blur. The app logs which path it took.

## 12. Menus and shortcuts

- macOS menu bar: TermiNai (Settings, Quit), Shell (New Session, Close Session), Edit (Copy, Paste, Select All, Find), View (Toggle Sessions, Toggle Right Panel, Next Work Tree, Previous Work Tree, Bigger, Smaller, Reset Size), Window.
- The same shortcuts on Linux with Ctrl-Shift for terminal-colliding keys.
- Cmd-Shift-P (Ctrl-Shift-P off macOS) opens a command palette over the main window: a search field, the shortcuts' own commands under their group headings, a filter that matches a name by its letters in order, the arrow keys to move, Enter to run, Escape or a press outside to close. It runs the same actions as the menus and hands focus back to what held it before opening.

## 13. Acceptance

- Each chapter's tasks ticked in `TASKS.md` with a passing review in `tasks/reviews.md`.
- `scripts/check.sh` passes: fmt, clippy with `-D warnings`, tests, no file over 500 lines.
- CI green on macOS and Ubuntu.

## 14. Icon and the macOS app

- The icon is Ely, a girl with long pink hair, holding a terminal in front of her.
- macOS: the icon on the rounded square macOS gives app icons. Linux: the figure alone, no ground, flat, as Papirus draws.
- `scripts/mac-app.sh` builds `TermiNai.app` from a release build with its icon, signed ad hoc, or for a release with Developer ID and notarized, and a disk image holding it beside a link to Applications.

## 15. Release

- A release on Gitea, tagged `vVERSION`, carries two builds: the macOS disk image (Apple silicon, signed with Developer ID and notarized) and a Linux tarball (x86_64).
- The Linux tarball carries the icon and a desktop entry, and the window names itself after it, `com.zacharyzhang.terminai`, as the macOS bundle does.
- Each build comes from its platform's script: `scripts/mac-app.sh`, `scripts/linux-tar.sh`. The macOS one runs on the signing runner, through the Release workflow.

## Deferred

Splits, tabs inside a session, profiles, key rebinding, kitty graphics, sixel, push and pull, quick terminal.
