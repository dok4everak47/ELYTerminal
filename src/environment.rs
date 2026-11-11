//! The environment panel: what the shown folder sets up, read from its files.

use std::path::{Path, PathBuf};

use gpui::{AppContext, Context, Task};

pub mod probe;
#[cfg(test)]
mod tests;
mod view;

use probe::{Environment as Found, Tool, Variable};

/// The environment panel's state.
#[derive(Default)]
pub struct EnvironmentPanel {
    folder: Option<PathBuf>,
    found: Found,
    reading: Option<Task<()>>,
}

impl EnvironmentPanel {
    /// Reads the folder's files off the main thread; a read of a folder since left is dropped.
    pub fn show(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let folder = folder.to_path_buf();
        if self.folder.as_deref() == Some(folder.as_path()) {
            return;
        }
        self.folder = Some(folder.clone());
        self.found = Found::default();
        let asked = folder.clone();
        let found = cx.background_spawn(async move {
            let result = probe::probe(&asked);
            (result, asked)
        });
        self.reading = Some(cx.spawn(async move |panel, cx| {
            let (found, folder) = found.await;
            panel
                .update(cx, |panel, cx| {
                    panel.reading = None;
                    if panel.folder.as_deref() == Some(folder.as_path()) {
                        panel.found = found;
                    } else {
                        log::debug!("environment: a read of a folder since left is dropped");
                    }
                    cx.notify();
                })
                .ok();
        }));
    }

    /// Reads the shown folder again, whatever the panel holds.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        self.folder = None;
        self.show(&folder, cx);
    }
}

impl EnvironmentPanel {
    /// The tools the folder names, for the view.
    fn tools(&self) -> &[Tool] {
        &self.found.tools
    }

    /// The variables the folder exports, for the view.
    fn variables(&self) -> &[Variable] {
        &self.found.variables
    }

    /// The files that named a tool, for the header.
    fn sources(&self) -> &[PathBuf] {
        &self.found.sources
    }
}
