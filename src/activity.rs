//! The activity dashboard: agent activity over time, counted from the events the app already hears.

use std::time::Instant;

use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    App, AppContext, Bounds, Context, Global, Render, Subscription, Window, WindowBounds,
    WindowDecorations, WindowOptions, actions, px, size,
};

use crate::{
    app::APP_ID,
    term::{Block, State, TerminalEvent},
};

pub mod stats;
#[cfg(test)]
mod tests;
mod view;

use stats::{Kind, Sample, Span};

/// Which kind an event counts as; none for one the dashboard does not count.
pub fn kind(event: &TerminalEvent) -> Option<Kind> {
    match event {
        TerminalEvent::Folder(_) => Some(Kind::Folder),
        TerminalEvent::Bell => Some(Kind::Bell),
        TerminalEvent::Shows(Some(State::Working)) => Some(Kind::Turn),
        TerminalEvent::Block(block) => Some(if failed(block) {
            Kind::Failed
        } else {
            Kind::Command
        }),
        TerminalEvent::Exited(_) => Some(Kind::Exit),
        TerminalEvent::Title(_)
        | TerminalEvent::Shows(_)
        | TerminalEvent::Agent(_)
        | TerminalEvent::Resume(_) => None,
    }
}

/// Whether a command block counts as a failure.
pub fn failed(block: &Block) -> bool {
    block.ended.is_some_and(|code| code != 0)
}

actions!(terminai, [OpenActivity]);

/// The events every session has reported, kept in memory; nothing is read from disk or sent away.
#[derive(Default)]
pub struct Activity {
    samples: Vec<Sample>,
}

impl Global for Activity {}

impl Activity {
    /// Installs the collector before any window opens.
    pub fn init(cx: &mut App) {
        cx.set_global(Self::default());
    }

    /// Counts one event the workspace heard; observing windows redraw.
    pub fn note(cx: &mut App, kind: Kind) {
        let sample = Sample {
            at: Instant::now(),
            kind,
        };
        stats::push(&mut cx.global_mut::<Self>().samples, sample);
    }

    /// The samples, oldest first, for the window to read.
    pub fn samples(cx: &App) -> &[Sample] {
        &cx.global::<Self>().samples
    }
}

/// Registers the dashboard action; the View menu opens it.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenActivity, cx| open_window(cx));
}

/// Opens the dashboard, or brings the open one forward.
fn open_window(cx: &mut App) {
    let open = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<ActivityWindow>());
    if let Some(window) = open {
        log::info!("activity: the window comes forward");
        if let Err(error) = window.update(cx, |_, window, _| window.activate_window()) {
            log::error!("activity: the window did not come forward: {error:#}");
        }
        return;
    }
    let bounds = Bounds::centered(None, size(px(760.0), px(560.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(gpui::TitlebarOptions {
            title: Some("Agent Activity".into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        cx.new(ActivityWindow::new)
    }) {
        Ok(_) => log::info!("activity: the window opens"),
        Err(error) => log::error!("activity: the window did not open: {error:#}"),
    }
}

/// The dashboard window: a span switch, six numbers, a bar chart and recent events.
pub struct ActivityWindow {
    span: Span,
    _activity: Subscription,
}

impl ActivityWindow {
    fn new(cx: &mut Context<Self>) -> Self {
        let activity = cx.observe_global::<Activity>(|_, cx| cx.notify());
        Self {
            span: Span::default(),
            _activity: activity,
        }
    }

    fn set_span(&mut self, span: Span, cx: &mut Context<Self>) {
        if self.span != span {
            self.span = span;
            cx.notify();
        }
    }
}

impl Render for ActivityWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        crate::ui::apply(window, cx);
        view::render(self.span, cx)
    }
}
