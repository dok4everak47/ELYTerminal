use std::{
    env, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use gpui::{App, Global};

use super::{drop::Quote, pty::Launch};

/// Each script, by its path under the integration folder.
const SCRIPTS: [(&str, &str); 5] = [
    (
        "zsh/.zshenv",
        include_str!("../../assets/shell-integration/zsh/.zshenv"),
    ),
    (
        "zsh/hooks.zsh",
        include_str!("../../assets/shell-integration/zsh/hooks.zsh"),
    ),
    (
        "bash/terminai.bash",
        include_str!("../../assets/shell-integration/bash/terminai.bash"),
    ),
    (
        "fish/vendor_conf.d/terminai.fish",
        include_str!("../../assets/shell-integration/fish/vendor_conf.d/terminai.fish"),
    ),
    (
        "pwsh/terminai.ps1",
        include_str!("../../assets/shell-integration/pwsh/terminai.ps1"),
    ),
];

/// The folder the scripts live in, written at start.
pub struct ShellIntegration(pub PathBuf);

impl Global for ShellIntegration {}

impl ShellIntegration {
    /// Writes the scripts into the platform's data folder and keeps its path.
    pub fn init(cx: &mut App) -> anyhow::Result<()> {
        let dir = std::env::var("XDG_DATA_HOME")
            .ok()
            .map(PathBuf::from)
            .or_else(dirs::data_local_dir)
            .context("shell integration: the platform names no data folder")?
            .join("TermiNai")
            .join("shell-integration");
        install(&dir)?;
        cx.set_global(Self(dir));
        Ok(())
    }
}

/// Writes the scripts into `dir`, replacing any that differ.
pub fn install(dir: &Path) -> anyhow::Result<()> {
    for (name, text) in SCRIPTS {
        let path = dir.join(name);
        match fs::read_to_string(&path) {
            Ok(kept) if kept == text => continue,
            Ok(_) => {}
            Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => {}
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("shell integration: cannot read {}", path.display()));
            }
        }
        let folder = path
            .parent()
            .context("shell integration: a script has no folder")?;
        fs::create_dir_all(folder)
            .with_context(|| format!("shell integration: cannot create {}", folder.display()))?;
        fs::write(&path, text)
            .with_context(|| format!("shell integration: cannot write {}", path.display()))?;
        log::info!("shell integration: wrote {}", path.display());
    }
    Ok(())
}

/// How a shell of this file name reads a path typed into it: PowerShell alone expands nothing inside single quotes.
fn quoting(name: &str) -> Quote {
    match name {
        "pwsh" | "powershell" => Quote::PowerShell,
        _ => Quote::Posix,
    }
}

/// How to start `shell`, or the login shell when empty, in `cwd` so it reports its folder.
pub fn launch(shell: &str, cwd: PathBuf, dir: &Path) -> anyhow::Result<Launch> {
    let path = if shell.is_empty() {
        default_shell()?
    } else {
        // The settings checked this path; the session runs no other.
        crate::settings::program_path("shell", shell).context("shell integration")?
    };
    let name = Path::new(&path)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut launch = Launch {
        program: (!shell.is_empty()).then(|| (path.clone(), Vec::new())),
        cwd,
        env: Vec::new(),
        reports: true,
        quote: quoting(&name),
    };
    // For macOS/zsh, wrap every command with `-i -c 'exec ...'` so .zshenv loads and emits OSC 7.
    #[cfg(target_os = "macos")]
    if name.as_str() == "zsh" {
        // Keep original path for ZDOTDIR env var but wrap the actual command.
        if let Some((cmd_path, args)) = launch.program.take() {
            launch.program = Some((
                cmd_path.clone(),
                vec![
                    "-i".into(),
                    "-c".into(),
                    format!(
                        "exec {} {}",
                        cmd_path.replace('\'', "'\"'\"'"),
                        args.join(" ")
                    ),
                ],
            ));
        }
    }
    let script = |name: &str| dir.join(name).display().to_string();
    // The zsh hooks are reachable on their own, for a config whose system /etc/zshenv takes ZDOTDIR back.
    launch
        .env
        .push(("TERMINAI_ZSH_INTEGRATION".into(), script("zsh")));
    match name.as_str() {
        "zsh" => {
            if let Ok(zdotdir) = env::var("ZDOTDIR") {
                launch.env.push(("TERMINAI_ZSH_ZDOTDIR".into(), zdotdir));
            }
            launch.env.push(("ZDOTDIR".into(), script("zsh")));
        }
        "bash" => {
            let rcfile = script("bash/terminai.bash");
            launch.program = Some((path.clone(), vec!["--rcfile".into(), rcfile]));
            if cfg!(target_os = "macos") {
                launch.env.push(("TERMINAI_BASH_LOGIN".into(), "1".into()));
            }
        }
        "fish" => {
            let previous = env::var("XDG_DATA_DIRS").unwrap_or_default();
            let rest = if previous.is_empty() {
                "/usr/local/share:/usr/share"
            } else {
                &previous
            };
            let data = format!("{}:{rest}", dir.display());
            launch.env.push(("XDG_DATA_DIRS".into(), data));
            launch
                .env
                .push(("TERMINAI_FISH_XDG_DATA_DIRS".into(), previous));
        }
        "pwsh" | "powershell" => {
            let file = script("pwsh/terminai.ps1").replace('\'', "''");
            launch.program = Some((
                path.clone(),
                vec![
                    "-NoLogo".into(),
                    "-NoExit".into(),
                    "-ExecutionPolicy".into(),
                    "Bypass".into(),
                    "-Command".into(),
                    format!(
                        "try {{ . '{file}' }} catch {{ [Console]::Error.WriteLine(\"TermiNai: shell integration failed: $_\"); exit 1 }}"
                    ),
                ],
            ));
        }
        _ => {
            launch.reports = false;
            log::info!("shell integration: none for {path}; its folder goes unreported")
        }
    }
    log::info!("shell integration: {path} as {name}");
    Ok(launch)
}

fn default_shell() -> anyhow::Result<String> {
    Ok(super::unix::login_shell_path()?)
}

#[cfg(test)]
mod tests;
