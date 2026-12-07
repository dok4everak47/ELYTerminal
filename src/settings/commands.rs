//! What each folder's session runs, and the checks it passes.

use std::path::{Path, PathBuf};

use anyhow::Context as _;

use super::Settings;

/// The path a folder's command is kept under: its real path where the platform names one.
pub fn key(folder: &Path) -> PathBuf {
    folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf())
}

impl Settings {
    /// The command a session in `folder` runs at its first prompt, if one is kept.
    pub fn command_for(&self, folder: &str) -> Option<&str> {
        self.session_commands.get(folder).map(String::as_str)
    }

    /// Keeps `command` for `folder`; an empty command drops what the folder kept.
    pub fn remember_command(&mut self, folder: &str, command: &str) {
        let command = command.trim();
        if command.is_empty() {
            self.session_commands.remove(folder);
        } else {
            self.session_commands
                .insert(folder.to_string(), command.to_string());
        }
    }

    /// Every kept resume command names a program and one line of arguments.
    pub(super) fn check_resumes(&self) -> anyhow::Result<()> {
        for kept in &self.sessions {
            if let Some(report) = &kept.resume {
                report
                    .check()
                    .with_context(|| format!("sessions keeps a resume for {:?}", kept.folder))?;
            }
        }
        Ok(())
    }

    /// Every kept folder is a full path, and its command is one line and not empty.
    pub(super) fn check_commands(&self) -> anyhow::Result<()> {
        for (folder, command) in &self.session_commands {
            anyhow::ensure!(
                Path::new(folder).is_absolute(),
                "session_commands holds {folder:?}, which is not a full path"
            );
            anyhow::ensure!(
                !command.trim().is_empty(),
                "session_commands holds an empty command for {folder:?}"
            );
            anyhow::ensure!(
                !command.contains(['\n', '\r']),
                "session_commands runs more than one line for {folder:?}"
            );
        }
        Ok(())
    }
}
