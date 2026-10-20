//! Hermes' report: a plugin of its own, which `hermes plugins` enables and removes.

use std::{
    env, fs,
    io::{ErrorKind, Read},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context as _, bail};

/// The plugin's name, the files it is made of, and what they hold.
pub const NAME: &str = "elyterminal-agent-status";
const MANIFEST: &str = "plugin.yaml";
const PLUGIN: &str = "__init__.py";
const YAML: &str = include_str!("../../assets/agent-hooks/hermes/plugin.yaml");
const PY: &str = include_str!("../../assets/agent-hooks/hermes/plugin.py");
/// How long Hermes' own CLI may take before the button names it stuck.
const WAIT: Duration = Duration::from_secs(60);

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
    Ok(PY.replace("@EXE@", &program))
}

/// Whether the plugin on disk is this copy's, both of its files.
pub fn current(exe: &Path, file: &Path) -> bool {
    let manifest = file.with_file_name(MANIFEST);
    fs::read_to_string(&manifest).is_ok_and(|kept| kept == YAML)
        && text(exe).is_ok_and(|text| fs::read_to_string(file).is_ok_and(|kept| kept == text))
}

/// Writes the plugin and has Hermes enable it, or has Hermes remove it.
pub fn edit(exe: &Path, add: bool, home: &Path) -> anyhow::Result<()> {
    let folder = folder(home);
    let hermes = program()?;
    if add && let Err(error) = write(exe, &folder) {
        leave_none(&folder);
        return Err(error);
    }
    let done = run(&hermes, add, home);
    if add && done.is_err() {
        // Enabling failed: leave no plugin Hermes has not taken.
        leave_none(&folder);
    }
    done
}

/// Removes what an install wrote, since Hermes has not taken it.
fn leave_none(folder: &Path) {
    match fs::remove_dir_all(folder) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => log::warn!("agents: cannot remove {}: {error}", folder.display()),
    }
}

/// The plugin's two files, written whole.
pub(crate) fn write(exe: &Path, folder: &Path) -> anyhow::Result<()> {
    let text = text(exe)?;
    fs::create_dir_all(folder)
        .with_context(|| format!("agents: cannot create {}", folder.display()))?;
    for (name, body) in [(MANIFEST, YAML), (PLUGIN, text.as_str())] {
        let file = folder.join(name);
        fs::write(&file, body)
            .with_context(|| format!("agents: cannot write {}", file.display()))?;
    }
    Ok(())
}

/// `hermes plugins enable` or `remove`, on the same home this app found, and no longer than `WAIT`.
fn run(hermes: &Path, add: bool, home: &Path) -> anyhow::Result<()> {
    let doing = if add { "enable" } else { "remove" };
    let mut command = Command::new(hermes);
    if add {
        command.args(["plugins", "enable", NAME, "--no-allow-tool-override"]);
    } else {
        command.args(["plugins", "remove", NAME]);
    }
    let mut child = command
        .env("HERMES_HOME", home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("agents: cannot run {}", hermes.display()))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < WAIT => thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                bail!(
                    "agents: hermes {doing} {NAME} took over {} s",
                    WAIT.as_secs()
                );
            }
            Err(error) => bail!("agents: cannot run {}: {error}", hermes.display()),
        }
    };
    let mut out = String::new();
    let mut err = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        pipe.read_to_string(&mut out)
            .with_context(|| format!("agents: cannot read hermes {doing}'s output"))?;
    }
    if let Some(mut pipe) = child.stderr.take() {
        pipe.read_to_string(&mut err)
            .with_context(|| format!("agents: cannot read hermes {doing}'s error"))?;
    }
    if !status.success() {
        bail!(
            "agents: hermes {doing} {NAME} failed: {status}: {}",
            err.trim()
        );
    }
    log::debug!(
        "agents: hermes {} {NAME}: {}",
        if add { "enabled" } else { "removed" },
        out.trim()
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
