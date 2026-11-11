//! The ports panel: what of the user's is listening, `lsof`'s answer.

use std::time::{Duration, Instant};

use gpui::{AppContext, Context, SharedString, Task, Window};

use crate::settings::{PanelTab, SettingsStore};

pub(crate) mod parse;
#[cfg(test)]
mod tests;
mod view;

/// Another scan waits this long after one started, so a burst of events reads once.
const GAP: Duration = Duration::from_secs(2);

/// The ports panel's state.
pub struct Ports {
    entries: Vec<parse::Entry>,
    /// The scan in flight, so a burst reads once.
    reading: Option<Task<()>>,
    /// When the last scan started.
    last: Option<Instant>,
    /// What the last scan failed with, until the next one.
    error: Option<SharedString>,
    /// Follows the settings, so a scan meets the tab the moment it shows.
    _settings: gpui::Subscription,
}

impl Ports {
    /// The panel starts empty; the first read comes when the Ports tab shows.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = cx.observe_global_in::<SettingsStore>(window, |ports, _, cx| {
            if SettingsStore::get(cx).panel == PanelTab::Ports {
                ports.shown(cx);
            }
        });
        Self {
            entries: Vec::new(),
            reading: None,
            last: None,
            error: None,
            _settings: settings,
        }
    }

    /// Reads while the Ports tab is the shown one; a burst inside the gap reads once.
    pub fn shown(&mut self, cx: &mut Context<Self>) {
        if self.reading.is_some() || self.last.is_some_and(|at| at.elapsed() < GAP) {
            return;
        }
        self.scan(cx);
    }

    /// Reads now, whatever the gap says; the Refresh button asks.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.reading.is_some() {
            return;
        }
        log::info!("ports: a scan was asked for");
        self.scan(cx);
    }

    fn scan(&mut self, cx: &mut Context<Self>) {
        self.last = Some(Instant::now());
        log::info!("ports: scanning");
        let scan = cx.background_spawn(async move {
            std::process::Command::new("lsof")
                .args(["-nP", "-iTCP", "-sTCP:LISTEN", "+c0"])
                .output()
                .map(|out| parse::parse(&String::from_utf8_lossy(&out.stdout)))
        });
        self.reading = Some(cx.spawn(async move |ports, cx| {
            let scan = match scan.await {
                Ok(table) => Ok(table),
                Err(error) => Err(format!("lsof failed: {error}")),
            };
            ports
                .update(cx, |ports, cx| {
                    ports.reading = None;
                    match scan {
                        Ok(table) => {
                            ports.error = None;
                            if ports.entries != table {
                                log::info!("ports: {} listening", table.len());
                                ports.entries = table;
                            }
                        }
                        Err(error) => {
                            log::error!("ports: {error}");
                            ports.error = Some(error.into());
                        }
                    }
                    cx.notify();
                })
                .ok();
        }));
    }
}
