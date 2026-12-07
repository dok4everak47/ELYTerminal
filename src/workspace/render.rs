use super::*;

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::apply(window, cx);
        self.forget_closed_peek(cx);
        self.background.fit(window);
        self.wallpaper.settle(window, cx);
        let now = Instant::now();
        if let Some(wish) = ticking::reduced_motion()
            && cx.reduce_motion() != wish
        {
            cx.set_reduce_motion(wish);
            cx.global_mut::<Theme>().reduced_motion = wish;
        }
        let still = cx.reduce_motion() || cx.theme().reduced_motion;
        let viewport = f32::from(window.viewport_size().width);
        let settings = SettingsStore::get(cx);
        let sigil_shown = settings.show_sessions
            && sigil::shown(
                viewport,
                self.side_width(Side::Sessions, settings, true),
                self.side_width(Side::Panel, settings, settings.show_panel),
            );
        self.tick(now, sigil_shown, cx);
        wallpaper::through(window, cx);
        let settings = SettingsStore::get(cx);
        let workspace = cx.entity();
        let tip =
            |shown: bool, what: &str| format!("{} {what}", if shown { "Hide" } else { "Show" });
        // It leads the first column or ends the last.
        let left = column_toggle(
            &workspace,
            ("toggle-sessions", IconName::PanelLeft),
            tip(settings.show_sessions, "sessions"),
            |settings| settings.show_sessions = !settings.show_sessions,
        );
        let right = column_toggle(
            &workspace,
            ("toggle-panel", IconName::PanelRight),
            tip(settings.show_panel, "Git and Files"),
            |settings| settings.show_panel = !settings.show_panel,
        );
        let end = column::header_end(right);
        let mut shell = ColumnShell::new("workspace").glass();
        let shown = self
            .sessions
            .get(self.active)
            .map(|session| session.terminal.clone());
        let mut terminal = ShellColumn::new("terminal")
            .title(self.title(cx))
            .children(shown);
        if settings.show_sessions {
            let home = dirs::home_dir();
            let editor = settings.editor.trim();
            let editor = (!editor.is_empty()).then_some(editor);
            let list = column::list(
                column::Listing {
                    workspace: &workspace,
                    sessions: &self.sessions,
                    active: self.active,
                    home: home.as_deref(),
                    now,
                    folded: &self.folded,
                    condensed: settings.sessions_condensed,
                    editor,
                    renaming: self.rename.as_ref(),
                },
                cx,
            );
            let new = column::sessions_actions(&workspace);
            // Narrow, the header keeps its toggle and action; the sigil needs room of its own.
            let leading = if sigil_shown {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(sigil::sigil(
                        sigil::pulse(&self.sessions, now, cx),
                        now,
                        still,
                        cx,
                    ))
                    .child(left)
                    .into_any_element()
            } else {
                left.into_any_element()
            };
            shell = shell.column(
                self.side_column(Side::Sessions, cx)
                    .leading(leading)
                    .action(new)
                    .child(
                        div()
                            .id("sessions")
                            .size_full()
                            .overflow_y_scroll()
                            .p_2()
                            // A shade deeper than the terminal behind it, as Tellurion's sidebar sits.
                            .bg(column::deep_ground(cx))
                            .child(list),
                    ),
            );
        } else {
            terminal = terminal.leading(left);
        }
        if settings.show_panel {
            shell = shell.column(terminal).column(
                self.side_column(Side::Panel, cx)
                    .action(end)
                    // Below the title bar, clear of the window buttons.
                    .children(column::panel_body(self, settings.panel)),
            );
        } else {
            shell = shell.column(terminal.action(end));
        }
        let menu = match self
            .menu
            .and_then(|(pid, _, _)| Some((pid, self.index_of(pid, cx)?)))
        {
            Some((pid, index)) => row::menu(
                &workspace,
                pid,
                &self.sessions[index],
                self.sessions.len(),
                self.movable(index, -1),
                self.movable(index, 1),
                herdr::shown(&self.sessions[index].terminal, cx),
            ),
            None => Menu::new(),
        };
        let request = self.menu.map(|(_, seq, at)| (seq, at));
        let (block_request, block_choices) = self.block_choices(cx);
        let dark = cx.theme().is_dark();
        // The image lies under every column, clipped to the window, behind the grid's text too.
        let shell = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .children(self.wallpaper.element(settings, dark))
            .child(shell);
        // The context sits above the focus root, so its keys work wherever focus is.
        div()
            .size_full()
            .key_context(CONTEXT)
            .map(menus::window_actions)
            .on_action(cx.listener(|this, _: &ToggleSessions, _, cx| {
                this.toggle(
                    |settings| settings.show_sessions = !settings.show_sessions,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &TogglePanel, _, cx| {
                this.toggle(|settings| settings.show_panel = !settings.show_panel, cx)
            }))
            .on_action(cx.listener(|this, _: &NewSession, window, cx| this.new_session(window, cx)))
            .on_action(
                cx.listener(|this, _: &CloseSession, window, cx| {
                    this.close(this.active, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &NextSession, window, cx| this.step(true, window, cx)))
            .on_action(
                cx.listener(|this, _: &PreviousSession, window, cx| this.step(false, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &LastSession, window, cx| this.select_last(window, cx)),
            )
            .on_action(cx.listener(|this, select: &SelectSession, window, cx| {
                this.select_slot(select.0, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &NextWorktree, window, cx| this.step_worktree(1, window, cx)),
            )
            .on_action(cx.listener(|this, _: &PreviousWorktree, window, cx| {
                this.step_worktree(-1, window, cx)
            }))
            .on_action(cx.listener(|this, tree: &SelectWorktree, window, cx| {
                this.select_worktree(tree.0, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &TogglePalette, window, cx| this.open_palette(window, cx)),
            )
            .on_action(cx.listener(|this, shown: &ShowSession, window, cx| {
                this.show_session(shown.0, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &NextWaiting, window, cx| this.next_waiting(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &OpenFolder, window, cx| this.open_launcher(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &NewWorktree, window, cx| this.open_worktree(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleQuick, w, cx| this.toggle_quick(w, cx)))
            .on_action(cx.listener(|this, _: &ToggleMission, w, cx| this.toggle_mission(w, cx)))
            .on_action(cx.listener(|this, _: &CloseMission, w, cx| this.close_mission(w, cx)))
            .when(self.quit_requested, |root| {
                root.on_key_down(cx.listener(Self::quit_on_enter))
            })
            .children(self.quit_dialog(cx))
            .child(
                ResizeBorder::new()
                    .when(self.background.see_through(), ResizeBorder::glass)
                    .child(
                        FocusScope::new(&self.focus).root().size_full().child(
                            ContextMenu::new("block-menu", block_choices)
                                .manual(block_request)
                                .size_full()
                                .child(
                                    ContextMenu::new("session-menu", menu)
                                        .manual(request)
                                        .size_full()
                                        .child(shell),
                                ),
                        ),
                    ),
            )
            .children(self.overlays(cx))
            .child(self.launcher.clone())
            .child(self.worktree.clone())
            .child(self.palette.clone())
    }
}
