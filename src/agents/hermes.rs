//! Hermes' report: a plugin of its own, which `hermes plugins` enables and removes.

use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context as _, bail};

/// The plugin's name, and the files it is made of.
pub const NAME: &str = "elyterminal-agent-status";
const MANIFEST: &str = include_str!("../../assets/agent-hooks/hermes/plugin.yaml");
const PLUGIN: &str = include_str!("../../assets/agent-hooks/hermes/plugin.py");

/// The home Hermes keeps: `HERMES_HOME`, else the platform's.
pub fn home() -> anyhow::Result<PathBuf> {
    if let Some(home) = env::var_os("HERMES_HOME").filter(|home| !home.is_empty()) {
        return Ok(PathBuf::from(home));
    }
    Ok(dirs::home_dir()
        .context("agents: the platform names no home folder")?
        .join(".hermes"))
}

/// The plugin's own folder.
pub fn folder(home: &Path) -> PathBuf {
    home.join("plugins").join(NAME)
}

/// The plugin as this copy of the app writes it, its program filled in.
pub fn text(exe: &Path) -> anyhow::Result<String> {
    let program = exe
        .to_str()
        .context("agents: the program's path is not UTF-8")?;
    let program = serde_json::to_string(program)?;
    Ok(PLUGIN.replace("@EXE@", &program))
}

/// Whether the plugin on disk is this copy's.
pub fn current(exe: &Path, file: &Path) -> bool {
    text(exe).is_ok_and(|text| fs::read_to_string(file).is_ok_and(|kept| kept == text))
}

/// Writes the plugin and has Hermes enable it, or has Hermes remove it.
pub fn edit(exe: &Path, add: bool, home: &Path) -> anyhow::Result<()> {
    let folder = folder(home);
    let hermes = program()?;
    if add {
        write(exe, &folder)?;
    }
    let done = run(&hermes, add, home);
    if add && done.is_err() {
        // Enabling failed: leave no plugin Hermes has not taken.
        let _ = fs::remove_dir_all(&folder);
    }
    done
}

/// The plugin's two files, written whole.
fn write(exe: &Path, folder: &Path) -> anyhow::Result<()> {
    let text = text(exe)?;
    fs::create_dir_all(folder)
        .with_context(|| format!("agents: cannot create {}", folder.display()))?;
    for (name, body) in [("plugin.yaml", MANIFEST), ("__init__.py", text.as_str())] {
        let file = folder.join(name);
        fs::write(&file, body)
            .with_context(|| format!("agents: cannot write {}", file.display()))?;
    }
    Ok(())
}

/// `hermes plugins enable` or `remove`, on the same home this app found.
fn run(hermes: &Path, add: bool, home: &Path) -> anyhow::Result<()> {
    let mut command = Command::new(hermes);
    if add {
        command.args(["plugins", "enable", NAME, "--no-allow-tool-override"]);
    } else {
        command.args(["plugins", "remove", NAME]);
    }
    let output = command
        .env("HERMES_HOME", home)
        .output()
        .with_context(|| format!("agents: cannot run {}", hermes.display()))?;
    if !output.status.success() {
        bail!(
            "agents: hermes {} {NAME} failed: {}: {}",
            if add { "enable" } else { "remove" },
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    log::debug!(
        "agents: hermes {} {NAME}: {}",
        if add { "enabled" } else { "removed" },
        String::from_utf8_lossy(&output.stdout).trim()
    );
    Ok(())
}

/// The `hermes` program: on `PATH`, or where its installer puts it.
fn program() -> anyhow::Result<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    let mut tried: Vec<PathBuf> = env::split_paths(&path)
        .map(|folder| folder.join("hermes"))
        .collect();
    if let Some(home) = dirs::home_dir() {
        tried.push(home.join(".local/bin/hermes"));
    }
    tried
        .into_iter()
        .find(|file| executable(file))
        .context("agents: no hermes to run, so its plugin is left alone")
}

fn executable(file: &Path) -> bool {
    fs::metadata(file).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}
