# Tasks

Progress truth. Top to bottom, one at a time. A task is ticked only after its codex review passes; rounds go in `tasks/reviews.md`, three at most.

## 2. Foundation

- [x] T01 Repo, crate, window: git, `.gitignore`, `Cargo.toml` with Ely pinned, `main.rs` opens one window through Ely, logging, `scripts/check.sh`, CI workflow, private Gitea repo, first push.

## 3. Settings model and storage

- [x] T02 `Settings` with defaults and ranges; load (missing file, missing field, bad file, bad value) and atomic save; tests.

## 4. Themes

- [x] T03 Built-in themes from upstream files; mapping onto Ely's `Palette`; dark-mode choice; tests.

## 5. Terminal engine

- [x] T04 PTY: spawn through alacritty's event loop, OSC 7 tap on the reader, child id, events to the app; tests.
- [x] T05 Shell integration for zsh, bash, fish, PowerShell, injected at launch; tests that zsh and bash report their folder.
- [x] T06 Terminal view: frame from the grid, colors and styles, wide and combining cells, cursor shapes and blink, font, line height, padding, resize.
- [x] T07 Box drawing, block elements and powerline shapes (U+E0B0–E0B7) painted as geometry; tests.
- [x] T08 Keys: xterm encoding, cursor mode, Option as Alt, kitty keyboard protocol, IME; tests.
- [x] T09 Mouse: selection, mouse reporting, wheel and scrollback, clipboard, copy on select, OSC 52, links; tests.
- [x] T10 Focus reporting, title, silent bell, scrollback limit, find.

## 6. Main window and layout

- [x] T11 `ColumnShell` with sessions, terminal and right columns; toggles kept in settings; window title; a transparent title bar over the window's background, as Ghostty's.

## 7. Sessions panel

- [x] T12 Sessions: new, close, select, keys, titles and folders, ended programs, bell marks.

## 8. Right panel: Files

- [x] T13 Git/Files switch; file tree of the session's folder with Git colors; open; reload on folder and prompt.

## 9. Right panel: Git

- [x] T14 Git through the command line: status, branch, stage, unstage, commit, log, diff; tests on a temp repo.
- [x] T15 Git panel: branch, changes, stage and unstage, commit, recent commits, diff view, errors.

## 10. Settings window

- [x] T16 Settings window: categories, General rows, live apply and save.
- [x] T17 Appearance: theme grids with previews, font, cursor with preview, opacity, blur, padding.
- [x] T18 Terminal rows: scrollback, Option as Alt, copy on select.

## 11. Background blur

- [x] T19 macOS and Windows: `Blurred` or `Transparent` or `Opaque` from settings, applied live.
- [x] T20 Wayland: `ext_background_effect_v1` on the window's surface.
- [x] T21 X11: `_KDE_NET_WM_BLUR_BEHIND_REGION` on the window.

## 12. Menus and shortcuts

- [x] T22 macOS menu bar; key bindings on all platforms.

## 13. Acceptance

- [x] T23 End-to-end checks, README, acceptance table, CI green on three platforms.

## 14. Icon and the macOS app

- [x] T24 Icon: Ely holding a terminal, on macOS's rounded square and alone for Windows and Linux; `scripts/mac-app.sh` builds `ELYTerminal.app` and its disk image.

## 15. Release

- [x] T25 Windows zip with the icon in the executable, Linux tarball with the icon and a desktop entry, the app id on Linux windows, their scripts; release v0.1.0 on Gitea with the three builds.

## 16. Fixes from the owner's first run

- [x] T26 On Windows every title bar control takes its press, Ely's window buttons too: in Ely, window buttons and header items occlude the drag region; the Git and Files switch moves below the title bar, centered; on Windows and Linux a gear in the title bar opens Settings; on Windows Ctrl-V pastes, as in Windows Terminal; the pointer over the terminal is the arrow; the settings window drops General, whose Shell and Start in lead Terminal, which lists every shortcut, and its categories and page scroll apart; the release's macOS disk image signed with Developer ID and notarized on the signing runner; release v0.1.1 with the three builds.

## 17. Omarchy

- [x] T27 On Omarchy 4, an Omarchy theme wears the system's current theme and follows each switch, the default there; the v0.1.1 Linux tarball rebuilt with it, in place of the old one on the release.
- [x] T28 Blur on Hyprland, which the owner found absent on Omarchy: Hyprland blurs behind a window only while its own `decoration:blur:enabled` is on, which Omarchy 4.0.4 turns off; the PRD, README, AGENTS.md, the acceptance table and the release notes say so, and how to turn it on.

## 18. herdr

- [x] T29 Inside herdr the right column follows herdr's focused pane, which the owner found frozen: herdr keeps its panes' OSC 7, so on macOS and Linux ELYTerminal reads the folder from herdr's socket while herdr's client runs in the session's foreground.
- [x] T30 The main window opens at the size it was left at, on macOS, Windows and Linux, which the owner asked for: the size is kept in the settings.
- [x] T31 Release v0.1.2 with T29 and T30: version 0.1.2; the macOS disk image, the Windows zip and the Linux tarball, each from its script; the notes say it fixes herdr compatibility and keeps the window's size.
- [x] T32 On Windows the right column follows herdr's focused pane too, which the owner found frozen there: ELYTerminal finds herdr's client under the session's shell, reads its arguments and variables, and asks herdr's named pipe.

## 19. Column widths

- [x] T33 The sessions and right columns resize by a drag on their border toward the terminal, on macOS, Windows and Linux, which the owner asked for: in Ely, a `ShellColumn` resizable between a least and a greatest width; the two widths kept in the settings.

## 20. Prompts, program status and notifications

- [x] T34 OSC 133 from the shell integration, which the owner asked for with everything below: zsh, bash, fish and PowerShell mark each prompt's start (A) and end (B), a command's start (C), and its end with the exit status (D); the tap reads any program's OSC 133; each session keeps its last command's status.
- [x] T35 Jump to prompt: a prompt's first row is marked once the prompt is drawn; Cmd-Up and Cmd-Down, and Cmd-Shift-Up and Cmd-Shift-Down, on macOS, Ctrl-Shift-Up and Ctrl-Shift-Down elsewhere, scroll to the prompt before or after the view's top, as in Ghostty.
- [x] T36 OSC 7501 program status, revision 0.4: reports checked as the spec checks them; records per terminal, by id, with clear and a cap of 256; a new prompt drops working, blocked and idle records, a full reset all; the support query answered with the states and kinds.
- [x] T37 OSC 9;4 progress as the root record until an OSC 7501 report; OSC 9, 777 and 99 notifications read, OSC 99's chunks, base64, ids, occasions, actions, close and query included; ConEmu's other OSC 9 commands are no notifications.
- [x] T38 Inside herdr, herdr's agent states from its snapshot are the session's records.
- [x] T39 Session rows show the status: working with its progress, waiting by kind, done, error, a failed last command; hover shows each record's program, title and message; a hidden session that starts waiting marks its row.
- [x] T40 System notifications on macOS, Windows and Linux through gpui's: a session that starts waiting, finishes or fails, and OSC 9, 777 and 99 requests, while the window is inactive or the session hidden, rate-limited; a press shows the window and the session.

## 21. Release

- [x] T41 Release v0.1.3 with T32 to T40: version 0.1.3; the macOS disk image, the Windows zip and the Linux tarball, each from its script; the notes list what changed.

## 22. Status marks that move

- [x] T42 The status marks move, which the owner asked for after aicss.dev's orbs: 3 by 3 dots in the state's color; work ripples, or fills by its progress, waiting dips, a settled state draws its shape, then holds; the window draws again only at the marks' steps while one moves.

## 23. Release

- [x] T43 v0.1.3 rebuilt with T42, which the owner asked for in place of a v0.1.4: the version stays 0.1.3; the macOS disk image, the Windows zip and the Linux tarball, each from its script, replace the old ones on the release; the tag moves to their commit; the notes say what changed.

## 24. Keys, links and Ely

- [x] T44 herdr's shortcuts work, which a user found dead: `cmd+shift+ctrl+[` and `]` on macOS, and the same keys as herdr reads them on Linux and Windows: under kitty's flags a key Shift makes a symbol of goes as its own key with Shift, the symbol its alternate, on macOS and Windows; on Windows keys go as win32-input-mode records, which ConPTY asks for and herdr reads; on Linux gpui keeps no key code, which the docs say.
- [x] T45 Cmd-press on macOS, Ctrl-press on Windows and Linux opens the link under the pointer, which the owner asked for, wherever the terminal shows one: inside herdr, which wraps long URLs at its pane's edge and passes no OSC 8 target on, while herdr takes the mouse the press goes to herdr, which opens its pane's link whole, web links only, as herdr does, Cmd heard as Ctrl on macOS.
- [x] T46 Ely peeks over the main window's top edge from behind it, which the owner asked for after the 0.1.3 film, with several faces and moves; a switch in Settings, Terminal, turns her off: a window of her own kept on the edge, macOS's child window, Windows' owned popup, X11's popup moved and stacked, Wayland's anchored popup; ten faces from the icon's paths, following the sessions' marks.

## 25. Release

- [x] T47 Release v0.1.4 with T44 to T46: version 0.1.4; the macOS disk image, the Windows zip and the Linux tarball, each from its script; the notes list what changed.

## 26. Ely on Windows

- [x] T48 Ely on Windows stands on the main window's top edge in a box her own size, which a user found broken in 0.1.4: gpui opened her window as large as the display when her box's middle lay off it, so she sat at its bottom and the rest of it took the clicks meant for the windows behind; her window is a bare popup, without the caption, border, corners and shadow gpui's popup carries, and the glue sets her size from her own DPI as well as her place on the pane's top edge.
- [x] T49 Ely moves all the time, as she does in the films, which the owner asked for after 0.1.4, where she stood still and only a press made her wink: rigged from the icon's paths as the films rig her, she bobs, her side locks sway and her ahoge breathes, she blinks and glances on her own, and each mood moves her through that rig, smoothly.

## 27. Release

- [x] T50 v0.1.4 rebuilt with T48 and T49, which the owner asked for in place of a v0.1.5: the version stays 0.1.4; the macOS disk image, the Windows zip and the Linux tarball, each from its script, replace the old ones on the release; the tag moves to their commit; the notes give the new SHA-256 and what changed.

## 28. Ely's place, sleep and frame

- [x] T51 Ely stands inside the main window at its bottom left while no room lies above it, which the owner asked for after 0.1.4, where on a window at the screen's top or full screen she stuck between the menu bar and the terminal, on macOS, Windows and Linux: her bottom stands on the pane's top edge while her box fits under the top of the work area of the main window's display, else on the pane's bottom edge, as far in from the left; on Wayland, which tells a client nothing of its place, on the bottom edge while the window is full screen, maximized or tiled at its top as gpui reports it, which it does for a window it draws itself.
- [x] T52 A press wakes Ely from her doze, which the owner asked for: she dozes after five calm minutes since the later of her mood's start and the last press, so a press wakes her for five more.
- [x] T53 Ely's window shows nothing but her, which the owner asked for after a line showed along its top on macOS: there her window is a borderless panel, without the titled frame gpui's popup carries, whose edge macOS draws; on Windows and Linux her window shows no frame, border or shadow.

## 29. Release

- [x] T54 Release v0.1.5 with T51 to T53: version 0.1.5; the macOS disk image, the Windows zip and the Linux tarball, each from its script; the notes list what changed.

## 30. The sessions column

- [x] T55 A session's row shows its folder's Git branch and the lines its changes add and drop, which the owner asked for after Tellurion's sidebar: the branch and the counts read off the main thread when a session opens and whenever its shell reports a folder, so at each prompt; a folder that is no work tree shows neither. A `flake.nix` puts the toolchain `rust-toolchain.toml` pins into a nix devShell, since this machine keeps cargo per project.

## 31. bash without a line editor

- [x] T56 A bash built without readline leaves the prompt's `\[` and `\]` guards off and is told so once at start, which the owner found as `\[\]bash-5.3$ \[\]` in place of a prompt: such a bash prints those markers as themselves where a bash with readline eats them, so the OSC 133 marks go in bare, which the terminal reads the same. nix's bash is one, and `nix develop` puts it first on PATH and names it in `SHELL`.

## 32. The agent a session runs

- [x] T57 A session's row names the coding agent leading its foreground, which the owner asked for after Tellurion's sidebar: on macOS and Linux the session's foreground is read twice a second, as herdr's follower reads it, and the name comes from the leader's executable or from its first two arguments, since a wrapper script or the node running it stands where the tool's own name would — nix's `exec -a claude` sets `argv[0]` and npm's launcher puts the script in `argv[1]`. Windows, which has no foreground group, is dropped from scope.

## 33. Windows is gone

- [x] T58 Windows is removed, which the owner asked for: only macOS has to work. The modules that existed for it are deleted, and the code its path threaded through `tap`, `pty`, `view`, `input`, `settings` and `git` is deleted with it; so are its three dependencies, the build dependency, the cargo config and CI's matrix entry. The Windows entries earlier in AGENTS.md stay as history, and Linux stays.

## 34. Answering a permission prompt

- [x] T59 A session blocked on a permission shows its prompt under its row, with Allow and Deny, which answer it without switching to the session: Enter for the selected "Yes", Escape for "No", sent only while the screen still shows that prompt, read as Tellurion reads Claude Code's and Codex's; else the button only shows the session. The card shows for OSC 7501's blocked permission or a herdr agent blocked with no kind; no other agent reports one yet.

## 35. OSC 7 from kitty's integration

- [x] T60 A session's folder is read from OSC 7's `kitty-shell-cwd://` as well as `file://`, which the owner found as a sidebar with no git: their zsh loads kitty's shell integration, which names the folder under that scheme, so the row and both panels stayed on the folder the session started in. The login shell being a dispatcher, nix's `swsh`, is why the app's own integration is not injected there; that is recorded, not changed.

## 36. zsh integration behind a system ZDOTDIR

- [x] T61 A zsh session's hooks load from `zsh/hooks.zsh`, which `.zshenv` sources and a config may source too, and the app exports `ELY_ZSH_INTEGRATION` naming it, which the owner needed because nix-darwin's `/etc/zshenv` exports `ZDOTDIR` before `$ZDOTDIR/.zshenv` is read: the app's own file never ran, so that zsh session reported no folder, title or prompt marks.

## 37. Sessions by project

- [x] T62 Sessions whose folders lie in one work tree stand under a header naming it, which the owner asked for after Tellurion's sidebar: the root is read with the branch, so `/tmp/x` and `/private/tmp/x` group together, and a work tree holding one session shows no header, so the column looks as before. The header says what its sessions are doing, `1 working · 1 waiting`, and how many run an agent; a press folds them while the window lives. A session keeps its index, so Cmd-N names the same one wherever it stands.

## 38. Agents report to their session

- [x] T63 Claude Code and Codex report what they are doing to their session's row, which the owner asked for after Tellurion's sidebar, whose agent states come from hooks it installs: Settings › Terminal's Agent hooks button merges one command per event into each agent's own config, `~/.claude/settings.json` and `~/.codex/hooks.json`, after whatever is already there, or takes them out again, and the file says which it offers. The command is this app's `hook` mode, run before any window opens: it reads the agent's JSON on stdin and writes one OSC 7501 record — the prompt as the title, the tool and its argument as the message, a permission as blocked, a stop as done — to the session's terminal, and does nothing in another terminal, which the app marks in every session, or for an event it does not know. zsh, bash and fish sessions export their terminal's path, so a hook whose daemon lost its own still reports. The prompt stays the title and the last tool the message as each report replaces the record whole, a file in a private folder holding them per session, its modes set on the files themselves whatever the umask and its id hex-encoded, one lock at a time, and only a prompt sets the title; a config counts as installed only when every event carries the hook under its own name, a config written keeps its mode and goes through a temp file of no guessable name, and a new one is 0600. Codex may ask once to trust the hooks before it runs them.
- [x] T64 Hermes reports what it is doing to its session's row too, which the owner asked for: it has no hook commands to merge into a config, so the same button writes it a plugin of its own, `~/.hermes/plugins/elyterminal-agent-status/`, and has `hermes plugins enable --no-allow-tool-override` take it in, or `hermes plugins remove` take it out, on the `HERMES_HOME` the app reads, else `~/.hermes`. The plugin registers Hermes' session, prompt, tool, approval and input hooks and runs the same `hook` mode, and only while the session set `ELYT_HOOK`. The plugin is current when its text is this copy's, the app's path baked in, and Hermes' own config lists it enabled, a quoted name read as its name; one the user disabled reads as none, and Install enables it again. It names its session in every report, an approval by its `session_key` where no `session_id` comes, so a new session starts clean, declares every hook it registers, and a session's finalize clears what its reset does. A failed enable leaves no plugin behind, its own cleanup's failure named beside it, and Hermes' own output goes to temp files of no guessable name.
- [x] T65 The sessions column shows its agents living, which the owner asked for after Tellurion: an agent's row leads with a pixel critter — Claude's, Hermes', a construct for the others — drawn in its agent's brand colors, its mood following the record: a working tool reads, edits, runs or thinks, a blocked one waits with a bob and a mark, an error shakes, a finish sparkles for six seconds, an idle one holds still but a Claude's blink; a session with no agent keeps its orb. The column's header carries a sigil: the orb at its heart, one lit slot per working agent, a middle ring blinking amber while one waits and red on an error, and a gold ring for two seconds after a finish; it shows only while the whole row of columns fits. On macOS the system's Reduce Motion freezes both, the critter then the source's plain sprite with centered eyes and no mark; elsewhere gpui's app-level flag does. A critter steps on GhosttyEXTREME's 160 ms frames, its film keyed by its agent and mood as the source keys its strips, so each mood starts at frame 0 and a progress change does not restart it; the sigil on its own 200 ms clock, the window drawing only while one moves — a folded row only for what the sigil shows, an agentless row keeping its orb's beat — and both hold still under reduced motion. The owner has confirmed the right to use that app's sprite here, though it is AGPLv3 and this tree MIT.

## 39. A row's actions

- [x] T66 A session's row acts, which the owner asked for after GhosttyEXTREME's sidebar: hovering it shows a chip — open the folder in the editor, more, close — where its shortcut badge stood; a right press or the ⋮ opens a menu of Rename…, Move Up, Move Down, Tab Color's six rows, Close Others and Close Session. Rename puts a field over the title, all of it selected; Enter or leaving keeps the typed name, trimmed, Escape keeps the old, and an empty name goes back to the program's. The program's title is cleaned of the glyphs an agent leads it with, and the user's name wins in the row, the column's header and the window title. A menu action names its session by its terminal's number, not its line, so a session that closes or moves while the menu stands is never mistaken for another. A colour draws a two-pixel bar down the row's left edge from Ely's palette, and Settings › Terminal's Editor names the program the chip opens a folder in, checked as the shell is, hidden while empty.
- [x] T67 A row shows its session living, as GhosttyEXTREME's sidebar does: its shortcut (⌘1…⌘8, ⌘9 for the last) while no pointer is over it; a blinking dot when a hidden session finishes, lit half a second and solid under Reduce Motion; a thin bar under a working row whose light crosses it, and a warning line under a waiting one; and a detail line that leads with how long the working, waiting or error state has lasted and the last reported action, then the agent, branch and counts. Settings › Terminal's Compact sessions drops a row's folder and its activity bar.

## 40. Background image

- [x] T68 The window shows a background image behind its text, which the owner asked for: Settings › Appearance › Window holds a full path with Browse, an image-opacity slider from 0 to 100% and an image-veil slider from 0 to 100%. The image fills the whole window, cropped to cover it and clipped at its edges; the sessions and right columns and the title bar show it through their cleared glass, and the veil, black on a dark theme and white on a light one, darkens it under their text so it stays legible. A program's OSC 11 ground still covers it. A readable file at a full path is required, checked as the shell is: the field refuses anything else and says why, a bad saved path stops the next start, and a readable file that is no image draws nothing, logged once. A changed path, opacity or veil applies at once; an edited file at the same path shows its cached pixels until restart.
- [ ] T74 The Background image row puts itself back, which the owner asked for: a Restore default button beside Browse takes all three fields — no image, opacity 100%, veil 35% — back together in one save, since no picture is the default and nothing is bundled. The trio is named once in `IMAGE_DEFAULTS`, which `Default for Settings` reads too, so the two cannot drift apart. The button is greyed out while the image already stands there and the field holds nothing, the field's say too, so a draft the keeper refused can still be cleared, and the press empties the field by hand after the save lands, since the field follows no store observer. `Settings::restore_background` and `background_is_default` are the model's whole share, and nothing in `wallpaper.rs` moves: the cleared path already runs `Wallpaper::follow`'s teardown and takes the columns' glass back.

## 41. DeepSeek Harness

- [ ] T69 DeepSeek Harness's sessions show its critter, which the owner asked for: the foreground detector names `dsh` by file name, and also by the `bin.js` a `dsh` shim `exec`s node on, under `@deepseek-ai/dsh/lib/` or `deepseek-harness/apps/cli/lib/`, since that launcher leaves no `dsh` in the leader's own name; `dsh` names it as a report's app too, and its row draws the construct every agent but Claude and Hermes has, in DeepSeek's blue. Settings installs no hook for it — its hooks are Claude Code's own shape, read from a `hooks.json` — so its state comes from the foreground alone.

## 42. Upstream, taken one by one

- [x] T70 The terminal shows a scrollbar over its history, taken from upstream T58: a thumb along the right edge, in Ely's sizes and colors, stands where the view stands in the history and a drag moves the view through it; it stays hidden without history, as on the alternate screen, and it answers the wheel a program has taken for the mouse.

- [x] T71 Fallback fonts, taken from upstream T60: `font_fallbacks` lists installed families the terminal tries in order for a character Font family lacks, through gpui's `Font::fallbacks`; each must load as the terminal draws it or the save is refused naming the field; Settings › Appearance lists one `FontPicker` per family with a remove button, then Add fallback, and a file from before reads as no fallbacks.

- [x] T72 A plain click on the line the shell reads moves its cursor there, taken from upstream T59: while OSC 133 says the shell reads a line, a click that stays in its cell, past the prompt the cursor's line shows, sends Left or Right arrows through the key encoder, one per character, soft wraps joined; never on the alternate screen, under mouse tracking or with a selection. A shell whose prompt says `click_events`, as fish from 4.1 does, hears the click as an SGR press and moves its own cursor instead.

- [x] T73 Files dropped on the terminal type their paths, taken from upstream T66: each escaped for the session's own shell and followed by a space, sent as a paste; a POSIX shell escapes the characters it reads specially, zsh's `^` and `~` among them, and PowerShell single-quotes the path with its quotes doubled. A path not in UTF-8 or holding a control character stops the drop, logged. `shot` plays a drop with `drop@x,y`, its paths in `SHOT_DROP`.

## 43. Tellurion's sidebar, portable parts

- [x] T75 A session pins to the top of the column, which the owner asked for from Tellurion's sidebar: a Pin menu item on the row toggles `pinned` on `Session`; the sessions reorder so pinned float first (stable, as `move_session` swaps), so grouping, Move Up/Down and the shortcut digits keep their meaning; a pinned row shows a pin in its leading, beside the status mark. No new data source.
- [x] T76 A work tree shows how far its branch is ahead or behind, which the owner asked for from Tellurion's sidebar: `git rev-list --count --left-right HEAD...@{upstream}` per folder, read with `git/summary`; the count rides the group header and, where a session stands alone, its row. No new backend, the call is git's own.
- [x] T77 A work tree whose sessions edit the same file at once is flagged, which the owner asked for from Tellurion's sidebar: `git::changes_file_set` gives each session the files its folder changed, under the folder's real path so two spellings of one folder meet, each file keeping the name git gave it, so two symlinks to one target stay two and a file gone since git named it still counts, read with `git/summary` at each prompt; `groups::clashing` marks the sessions of a group whose folders' sets meet in a file — two sessions in one folder share one set by construction, and git cannot say which shell changed what, so they are no clash — so the header says `N editing same file` and wears a warning file icon, and each such row wears one beside its status mark. No new backend: the sets come from `git status` as Files' marks do. A read is tagged with the folder it asked about and dropped once the session has left it, so a slow read of a large tree speaks over no newer one; every session of a folder that meets another is named, not one of them alone; a read that failed keeps the files it had; an unread folder flags nothing.
- [x] T78 The Dock badge shows the count waiting or unseen, which the owner asked for from Tellurion's sidebar: macOS alone, through `NSApp`'s `dockTile.badgeLabel` (gpui exposes no badge, so by Cocoa FFI in a `pet`-style module, `src/badge.rs` with `badge/macos`), set from the waiting and unseen sessions of every terminal window as they change, one number for both, taken away once none stands; it watches each `Workspace` as it is made, so one opened later counts too, and reads again when a window closes, which takes its sessions with it, and a session's two marks follow the state its row shows - waiting while it waits on you, its dot while it finished unseen, neither for any other state or for none - so one session is counted once; selecting it clears both, and it logs each label it wears.

### Not portable from Tellurion's sidebar

- Plan-meter (Claude/ChatGPT cost over 5h/week): needs per-agent token-cost data no source here produces (same gap as the task text), so it has no channel.
- localhost / port-listener cards: a separate dashboard panel, not a session-row feature, out of the sidebar's scope.
- PR checks (↑↓ + checks): ahead/behind is T76; the checks themselves need a remote-API token and a backend this app has no reason to grow, so only the git side is taken.

## 44. Where a session starts

- [x] T79 A new session opens in the folder the app last quit in, which the owner asked for: `last_folder` in the settings keeps the shown session's folder, written through `SettingsStore::update` 0.5 s after it rests, as the window's size is, so a folder taken in the half second before the app quits is lost; `StartIn::Last`, a fourth Start in beside Home, Session's folder and Last closed, reads it back, and `Settings::kept_folder` stands home in for a kept folder that is gone or that names none; the first session of a start takes it too, where before it always took home. A folder that is not text is logged and keeps none.

### How it was checked

- A start with no kept folder opened in home and kept `/Users/dok4ever`; with `last_folder` set to `/tmp`, the next start's log read `session 31801 opens in /tmp`, then kept `/private/tmp` as the shell reported it.

## 45. Ghostty 1.4.0, taken one by one

The owner asked what of Ghostty 1.4.0 (2026-10-27) this app can use. Its large pieces — splits dragged between tabs and windows, the quick terminal, the GTK renderer, the SSH `+ssh` wrapper with its terminfo installer, scrollback compressed on an idle thread, the pty read on a thread of its own, hidden tabs' GPU memory released — stand on a tab-and-split model or inside `alacritty_terminal`'s event loop and history, so they are not ported here; `tasks/acceptance.md` records why, not a task. What does port is the protocol layer, where this app owns the tap before the parser and so can answer sequences alacritty answers not at all: alacritty 0.26 answers two ANSI modes to DECRQM, drops `CSI ! p` whole, and knows neither 19 t nor DECXCPR.

- [ ] T80 Every kitty graphics command that names an id is answered, taken from Ghostty 1.4.0's "command validation and responses now match Kitty", which the owner asked for: today only `a=q` is answered with `OK`, so a client that waits on the reply to a bad image, a place of an image that is gone, or an action this terminal does not do waits forever. `graphics::read` reports what it cannot take as a refusal carrying the `i=` it was given, and `Graphics::apply` answers each command with an id — `OK`, or the code the spec gives the failure, `EINVAL` for data that is no base64, an image of no pixels or a transmission of no data, `ENOENT` for an image it never held, `ENOTSUP` for an action it does not do — as `ESC _ G i=ID;MESSAGE ST`, that code's words carrying the reason after it. The `q` a command carries is honoured as kitty reads it: `q=1` leaves out the `OK` alone, `q=2` and above every answer. A command that names no id is answered nothing, since the id this terminal invents for an unnamed image is the foreground's pid, no id a program could use, and a chunked transmission is answered once, on the chunk that ends it, under the id its first chunk named and the quiet its first chunk asked for, since the chunks after it name none — which the first draft missed, and yazi answered `OK` into its own keys and ran its shell command.
  - Acceptance: `cargo test -- graphics` answers `i=7,a=q` with `i=7;OK`; a bad base64 chunk, an empty transmission and an image of no pixels each with `EINVAL`; a place of an image never sent with `ENOENT`; `a=c` with `ENOTSUP`; and nothing for a chunk of `m=1`, for a command with no id, or under `q=2`; yazi's capability probe keeps its `OK`, and its chunked preview with `q=2` gets no answer at all.

- [ ] T81 Backspace follows Backarrow Key Mode (DECBKM, mode 67), taken from Ghostty 1.4.0: the tap's mode scanner carries the mode beside the mouse's and a full reset clears it as it clears them, and the legacy encoder sends `0x08` for Backspace while a program set it and `0x7f` otherwise, Ctrl keeping `0x08` either way as Ghostty sends it. The kitty protocol's own encoding is untouched: a program that asked for it reads `CSI 127 u`, and DECBKM is a legacy mode.
  - Acceptance: `cargo test -- tap` reads mode 67 against a real vte parse byte by byte, through a sequence split across reads and through `ESC c`; `cargo test -- keys` sends `0x08` with the mode set, `0x7f` with it clear, and `0x08` under Ctrl either way.

- [ ] T82 A program hears when the terminal it draws into is not visible, taken from Ghostty 1.4.0's visibility reports: the tap follows mode 2033 and reads `CSI ? 998 n` as a query, and the view answers `CSI ? 999 ; 1 n` while the session stands visible and `CSI ? 999 ; 2 n` while it does not, written as Ghostty's `device_status` writes them, again whenever that changes while the mode is set, and not when it turns on, since a program that wants the state it stands in asks for it. Visible here is what this app can know — the session is the one shown and its window is active — so a hidden session, a window in the background and a minimized window read as not visible, and an occluded window cannot, since gpui reports no occlusion. A question up in Ely's dialog does not read as a hidden view: the dialog takes the keys, not the focus a program hears of.
  - Acceptance: `cargo test -- tap` reads mode 2033 and the query against vte and across reads, and writes both reports; `shot` with a program that takes the tty raw and sets the mode, taken active and then inactive, has the program read `ESC [ ? 999 ; 1 n` then `ESC [ ? 999 ; 2 n`.

- [ ] T83 A paste the program did not agree to frame is confirmed first, taken from Ghostty 1.4.0's paste protection and its GHSA-4hwh fix, which counted a carriage return as no line ending: text holding `\r` or `\n` is shown in Ely's `ConfirmDialog` before it goes out, which names how many lines it holds over "Each line runs as a command.", and only the confirm pastes; a program whose terminal has bracketed paste on takes the text at once, since `keys::paste` strips ESC and Ctrl-C from a bracketed paste and so nothing can end its frame early, as Ghostty's default `clipboard-paste-bracketed-safe` reads it. A second paste while one is asked is logged and dropped, and the text is read again when the confirm lands, so a program that turned bracketed paste on meanwhile takes it framed.
  - Acceptance: `cargo test -- view::paste` counts a bare carriage return as an ending, a `\r\n` as one, and a tab or a control character as none; `shot` with `cmd-v` over a clipboard of two lines shows "Paste 2 lines?" over a program that took no bracketed paste, and a press on Paste sends the clipboard, logged `pastes N characters`; the same text into a program that set mode 2004 goes at once, logged `pastes 18 characters, bracketed`.

- [ ] T84 The selection and the middle button take their own settings, taken from Ghostty 1.4.0's `copy-on-select` rework and its `middle-click-action`: `copy_on_select` is a choice of None, Selection, Clipboard and Both, where Selection is the selection this system keeps — Linux's primary — and the clipboard stands in for it where there is none, and `middle_click` chooses Paste selection, Paste clipboard or Nothing, the first being what X11 does; both are Ely `SegmentedControl`s in Settings › Terminal, and a settings file from before, whose `copy_on_select` was a yes or a no, reads as Both and None.
  - Acceptance: `cargo test -- settings` reads both choices, their defaults, the yes and no of a file from before, and refuses a choice no one offers; `cargo test -- pointer` pastes the selection under the action that names it and nothing under Nothing.

- [ ] T85 Soft Terminal Reset (DECSTR, `CSI ! p`) resets what it names without clearing the screen, taken from Ghostty 1.4.0's esctest pass: vte 0.15 drops the sequence whole, so the tap spells it out in the read it arrives in — the keypad to numeric, insert and line-feed modes off, the cursor keys, origin and autowrap modes as a soft reset leaves them, the cursor shown, its style the default, G0 and G1 ASCII, and SGR reset — and the parser reads it as any other bytes. The screen, the cursor and the scrolling margins are left as they stand: resetting the margins homing the cursor is something a soft reset must not do, and alacritty gives no way to reset them without it. A reset split across two reads is left to the parser, which drops it as before: the four bytes of a soft reset arrive together in any program's write.
  - Acceptance: `cargo test -- soft` shows the spelling where a reset stands, none for a read without one, both of two resets spelled, and a screen that keeps its text while the attribute written after the reset is the default one — which the parser, left alone, does not.
- [ ] T86 The device status reports Ghostty 1.4.0 added are answered, since alacritty drops them: `CSI 19 t` reports the screen in characters, `CSI ? 6 n` (DECXCPR) reports the cursor with its page, and DECRQM answers the ANSI modes it knows are set or reset — insert and line-feed/new-line — while naming every other ANSI mode permanently reset, as xterm does, instead of alacritty's silence. Each answer comes through the tap's event to the view, which reads the grid, as `CSI 16 t` and `CSI 14 t` already do.
  - Acceptance: `cargo test -- tap` and `cargo test -- reports` show each answer's bytes, and one test shows the cursor after a `CSI 6 n` and a `CSI ? 6 n` in the same read being answered in the order they were asked.

- [ ] T87 A program can ask the window to resize, through `CSI 8 ; rows ; cols t`, taken from Ghostty 1.4.0 and off by default as its `vt-window-resize-allowed` is: a settings switch, read by the view, lets the sequence set the window's cell grid, and the request is ignored while the window is full screen, maximized or tiled — which gpui reports — since the window manager owns its size then.
  - Acceptance: `cargo test -- settings` reads the switch; `shot` with a program that sends the sequence at 80 by 24 shows the window's grid at the size it asked for, and a second run with the switch off shows it unchanged.

- [ ] T88 The kitty graphics this terminal does take follow the spec, taken from Ghostty 1.4.0's list: a delete is read by its `d=` letter as kitty reads it — `a` and `A` every image, `i` and `I` the one `i=` names, a lowercase letter taking the placements alone and an uppercase one the image with them — so `d=A`, which yazi sends whenever it leaves a file, clears what the terminal holds instead of being ignored for want of the `d=` as an image id the old reading wanted; a letter this terminal cannot do (`c`, `p`, `x`, `y`, `z`, `f`, which name placements and frames it keeps no record of) is refused `ENOTSUP` rather than passed by, and a delete that names no `d=` is `EINVAL`. A transmission that names an id the terminal already holds replaces that image, as the spec asks.
  - Acceptance: `cargo test -- graphics` reads each letter, shows `d=A` clearing every image and `d=i` leaving it, refuses `d=c` and a delete with no `d=`, and shows a re-transmission replacing the image of its id; `shot` with yazi clears every image at `d=A` in the log when it leaves a file.


- [ ] T89 Programs read and write any clipboard type, through kitty's clipboard protocol (OSC 5522 and its mode 5522), taken from Ghostty 1.4.0: the read asks first, in a dialog that shows what would leave, and a write over `clipboard_write_limit` bytes fails whole and leaves the clipboard as it was. Not started: it is the largest piece of 1.4 and no program this app's owner runs asks for it yet.

- [ ] T90 A session's `TERM` is this terminal's own, with its terminfo installed on remote hosts the way `ghostty +ssh` does, taken from Ghostty 1.4.0: today `TERM=xterm-256color`, which every program this app runs still reads for the keys, the links and the prompt marks, so the terminfo buys tmux the overline and the cursor style it cannot ask xterm-256color for. Not started: it is a CLI of its own and an install cache, and its gain is inside tmux alone.

- [ ] T91 An image a program places stands in the cells the terminal put it in, and the terminal keeps the placement itself, taken from Ghostty 1.4.0: `a=T` and `a=p` put an image at the cursor over the `r=` by `c=` cells it names, or over as many cells as its own pixels take, and `Graphics::placements` keeps it on the grid line the cursor stood on, so it scrolls with its text and leaves with it. Each `Frame` row carries the line it shows, and `images::paint` draws each placement on the row that line stands on, cut at the grid's edges as kitty cuts an image to its cells. A delete then names one: `d=c` takes the placements over the cursor's cell, `d=p` the one `p=` numbers, `d=q` that number's placement of the image `i=` names, `d=i` every one of an image, and an uppercase letter the image with them. The cells an image takes are worked out where the cell's own size is known — on the frame that draws it — so an image that arrives before the window's first paint is no larger than its pixels say, and `ESC c` drops the images the same read carried before it, which a deferred action would else have placed after the reset. Until now a plain `a=T` — `icat`, `timg`, any client that writes no placeholders — drew nothing at all, since only placeholder cells were painted. The cursor a placement takes is the one the view sees when the tap hands the command over, which is the cursor after the read that carried it: right for a program that writes its image and waits, as `icat` does, and wrong for one that writes an image and then moves the cursor in the same write, which would need the parse to hand the caret to the tap — the owner has decided that hook is not worth chasing, so the limit stands. `read` now returns the bytes up to each graphics sequence alone and releases the action on the read after, so the parser stands where the program put it before the image.
  - Acceptance: `cargo test -- graphics` shows a transmit over `r=`/`c=` cells and one over its own pixels, a placement keeping its line, each delete letter taking the placements it names — `d=q` only when its image matches, and refused when it names none — and an image taking its placements with it; `cargo test -- images` shows the cells an image's pixels take, rounded up; `cargo test -- tap` shows a reset dropping the images its read carried before it; `shot` with a program that writes an image, waits, and writes a second places them on lines 0 and 5, logged by `kitty graphics places image ... on line ...`.


### How the first four were checked

- `cargo test -- graphics`, `-- tap`, `-- keys` and `-- view::paste` pass; the whole suite passes but for the seven `term::shell` tests, which fail the same way on the tree before this change, this machine's devShell holding no zsh, fish or PowerShell.
- T82 end to end: a session ran `stty raw -echo`, sent `ESC [ ? 2033 h` and read its own stdin. `shot` activated the app and then let it go; the log read `modes Flags { … visibility: true }`, then `stands visible`, then `stands hidden`, and the file the program wrote held `ESC [ ? 999 ; 1 n ESC [ ? 999 ; 2 n`.
- T83 end to end: two lines on the clipboard and `cmd-v` over `cat -v` drew "Paste 2 lines?" over the grid, the log read `asks before pasting 2 line endings`, and a press on Paste ran `pastes N characters`. The same paste into a program that sent `ESC [ ? 2004 h` ran at once, logged `pastes 18 characters, bracketed`.

### Not portable from Ghostty 1.4.0

- Splits, their drag handle and moving a tab to a window: this app has sessions in one column, not tabs and splits.
- The Kitty graphics animation and relative placements: a second image model, not a fix; T88 takes the fixes alone, and T91 the placements.
- Scrollback compression, the pty read on its own thread, hidden tabs' GPU memory: all three live inside `alacritty_terminal`'s event loop, grid history and renderer, so porting them means forking what this app pins.
- The native process-exit bar, "Review Windows…" before quitting, AppleScript and Shortcuts entities, the search bar's find pasteboard, VoiceOver selection notices: window and platform chores this app does its own way, or cannot from gpui.
- `ghostty +ssh-cache`, `+explain-config`, `+show-config`, the pager: commands of a CLI this app does not have.

## 46. Taken back from v0.1.7

`origin/main` is the 0.1.6/0.1.7 line, 43 commits from 2026-10-19 that this branch never had: it was rewritten, so the two share no commit, and 40 of those commits are the T55–T66 work this branch re-did on its own. A merge was tried and left alone — 36 conflicted files, and the Windows support this branch dropped on 2026-10-19 coming back with it. The three pieces below are what it has and this branch does not, taken one at a time.

- [x] T92 Settings › Terminal checks for updates, ported from v0.1.7's `src/updates.rs`: a switch under Pet, on by default, checking at start and once a day; Check now checks at once; the row says what the check found, a newer release brings Download, which opens its page, and one an automatic check finds posts a notification whose press opens it. The file, its `check_updates` setting, its row and its `app::start` call came over as they stood, `curl` running off the main thread, and the one change is the URL: it reads this branch's own releases from Gitea's API until T93 moves them, and the Windows `CREATE_NO_WINDOW` block is left out, this branch having no Windows. The press is routed in `app.rs` before the sessions' own, by the tag `elyterminal-update`; the settings window observes `Updates`, so a check that lands redraws the row.
  - Acceptance: `cargo test -- updates` reads a tag's three numbers, compares them as numbers rather than text, and reads a Gitea release's JSON; `shot` on a fresh home logged `updates: checking for a release newer than 0.1.5` and `0.1.7 is out, newer than 0.1.5, at https://git.zacharyzhang.com/…/tag/v0.1.7`, the Terminal page showed the switch on and the row `ELYTerminal 0.1.7 is out; this is 0.1.5` beside Download and Check now, a press on Check now checked again, a press on Download logged `updates: Settings opens …`, and a press on the switch saved `check_updates is false`.
- [ ] T93 The project's hosting moves to GitHub, as v0.1.7 moved it: Ely reads from `ELY-Open-Source/Ely-GPUI-Components`, `scripts/release-asset.sh` uploads through `gh release upload` instead of Gitea's API and its `RELEASE_TOKEN`, and the README, the PRD and this file name that repository. The rev v0.1.7 pinned, `7f7a715`, is a newer Ely than this branch's `da3fdca` and has never been built against its calls, so the move lands with Ely's API read against them, one call site at a time, and `scripts/check.sh` green.
- [ ] T94 CI runs on the org's runners, as v0.1.7's workflow set it: macOS on `[self-hosted, macos-arm64]`, Linux in the job container that installs the libraries the tests link and runs them as a user, and no Windows job, since this branch has no Windows to build. The runners have to exist for this repository first, which is the org's choice rather than this tree's.

## 47. Sessions restored at start

- [x] T95 The app opens with every session it was left with, which the owner asked for: the settings keep each open session's folder, the name and colour its user gave it and its pin, in the column's order, with the one shown, and the next start opens them all again in those folders, applies the kept name, colour and pin, and shows the one that was shown. The list is saved at once when a session opens, closes, moves, pins, takes a colour or is renamed, 0.5 s after a select or a folder report, and once more before the quit confirmation ends the app. A folder the user has since deleted opens no session — logged — and the shown place follows the list, and with none left one session opens where Start in names; a folder deleted since is no bad settings file, as `last_folder`'s is not.
  - Acceptance: `settings::tests::kept_sessions_round_trip_and_check_their_places` and `a_file_without_sessions_keeps_none`; `app::tests::a_gone_folder_is_skipped_and_the_shown_session_moves_up` and `no_kept_session_opens_one_in_the_kept_folder`; end to end under a temp `HOME` with three kept folders, the log read the three opening in their order and `session 2 shown`, and the settings then held them again with the third's name, colour and pin; with no settings file one session opened in home and the file was written with it; `shot`'s Cmd-Q then Enter saved the session's folder before quitting.
