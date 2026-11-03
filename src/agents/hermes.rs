//! Hermes' report: a plugin of its own, which `hermes plugins` enables and removes.

use std::{
    env, fs,
    io::ErrorKind,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context as _, bail};

use super::pour;

/// The plugin's name, the files it is made of, and what they hold.
pub const NAME: &str = "terminai-agent-status";
/// The name it had before the app was renamed; Hermes still holds its copy.
const OLD_NAME: &str = "elyterminal-agent-status";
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

/// Whether Hermes has this copy's plugin, both files, and has it enabled.
pub fn current(exe: &Path, home: &Path) -> anyhow::Result<bool> {
    let folder = folder(home);
    let manifest = folder.join(MANIFEST);
    let manifest = match fs::read_to_string(&manifest) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("agents: cannot read {}", manifest.display()));
        }
    };
    let plugin = folder.join(PLUGIN);
    let kept = match fs::read_to_string(&plugin) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(error).with_context(|| format!("agents: cannot read {}", plugin.display()));
        }
    };
    Ok(manifest == YAML && kept == text(exe)? && enabled(home)?)
}

/// Whether Hermes' own config lists the plugin as enabled.
fn enabled(home: &Path) -> anyhow::Result<bool> {
    let file = home.join("config.yaml");
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(error).with_context(|| format!("agents: cannot read {}", file.display()));
        }
    };
    let mut plugins = false;
    let mut list = None;
    let mut on = false;
    let mut off = false;
    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim_end();
        let key = line.trim();
        if key.is_empty() {
            continue;
        }
        if line.len() == key.len() {
            let (name, value) = key.split_once(':').unwrap_or((key, ""));
            if name.trim() == "plugins" && !value.trim().is_empty() {
                bail!(
                    "agents: {} line {}: plugins is no block",
                    file.display(),
                    number + 1
                );
            }
            plugins = name.trim() == "plugins" && value.trim().is_empty();
            list = None;
            continue;
        }
        if !plugins {
            continue;
        }
        if let Some(item) = key.strip_prefix("- ") {
            match list {
                Some("enabled") if scalar(item) == NAME => on = true,
                Some("disabled") if scalar(item) == NAME => off = true,
                _ => {}
            }
            continue;
        }
        list = None;
        let Some((name, value)) = key.split_once(':') else {
            bail!("agents: {} line {}: no key", file.display(), number + 1);
        };
        match (name.trim(), value.trim()) {
            ("enabled", "") | ("enabled", "~") | ("enabled", "null") => list = Some("enabled"),
            ("disabled", "") | ("disabled", "~") | ("disabled", "null") => list = Some("disabled"),
            ("enabled", "[]") | ("disabled", "[]") => {}
            ("enabled", _) | ("disabled", _) => bail!(
                "agents: {} line {}: the plugins' {} is no block list",
                file.display(),
                number + 1,
                name.trim()
            ),
            _ => {}
        }
    }
    Ok(on && !off)
}

/// A block list's item with the quotes YAML may put around it taken off.
fn scalar(item: &str) -> &str {
    let item = item.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = item
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner;
        }
    }
    item
}

/// Writes the plugin and has Hermes enable it, or has Hermes remove it.
pub fn edit(exe: &Path, add: bool, home: &Path) -> anyhow::Result<()> {
    let folder = folder(home);
    let hermes = program()?;
    if add {
        retire(&hermes, home);
    }
    if add && let Err(error) = write(exe, &folder) {
        return Err(leaving(error, &folder));
    }
    let done = run(&hermes, add, home, WAIT, NAME);
    match done {
        // Enabling failed: leave no plugin Hermes has not taken.
        Err(error) if add => Err(leaving(error, &folder)),
        done => done,
    }
}

/// `error`, with why the plugin a failed install wrote stays behind.
pub(crate) fn leaving(error: anyhow::Error, folder: &Path) -> anyhow::Error {
    match leave_none(folder) {
        Ok(()) => error,
        Err(left) => error.context(format!("{left:#}")),
    }
}

/// Removes what an install wrote, since Hermes has not taken it.
fn leave_none(folder: &Path) -> anyhow::Result<()> {
    match fs::remove_dir_all(folder) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => {
            Err(error).with_context(|| format!("agents: cannot remove {}", folder.display()))
        }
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

/// Takes out the plugin the app installed before it was renamed, so Hermes keeps one copy.
fn retire(hermes: &Path, home: &Path) {
    let folder = home.join("plugins").join(OLD_NAME);
    if !folder.exists() {
        return;
    }
    match run(hermes, false, home, WAIT, OLD_NAME) {
        Ok(()) => {
            let _ = leave_none(&folder);
            log::info!("agents: removed {OLD_NAME}, the plugin from before the rename");
        }
        Err(error) => log::warn!("agents: cannot remove {OLD_NAME}: {error:#}"),
    }
}

/// `hermes plugins enable` or `remove`, on the same home this app found, and no longer than `wait`.
pub(crate) fn run(
    hermes: &Path,
    add: bool,
    home: &Path,
    wait: Duration,
    name: &str,
) -> anyhow::Result<()> {
    let doing = if add { "enable" } else { "remove" };
    let mut command = Command::new(hermes);
    if add {
        command.args(["plugins", "enable", name, "--no-allow-tool-override"]);
    } else {
        command.args(["plugins", "remove", name]);
    }
    // Files, not pipes: a descendant that holds them open holds nothing of ours.
    let base = env::temp_dir().join("terminai-hermes");
    let (out, out_file) = match pour(&base, 0o600) {
        Ok(spilled) => spilled,
        Err(error) => bail!("agents: cannot open hermes {doing}'s output: {error:#}"),
    };
    let (err, err_file) = match pour(&base, 0o600) {
        Ok(spilled) => spilled,
        Err(error) => {
            let _ = fs::remove_file(&out);
            bail!("agents: cannot open hermes {doing}'s error: {error:#}");
        }
    };
    let mut child = match command
        .env("HERMES_HOME", home)
        .stdin(Stdio::null())
        .stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file))
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            clear(&[&out, &err]);
            return Err(error).with_context(|| format!("agents: cannot run {}", hermes.display()));
        }
    };
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < wait => thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                clear(&[&out, &err]);
                bail!(
                    "agents: hermes {doing} {NAME} took over {} s",
                    wait.as_secs()
                );
            }
            Err(error) => {
                clear(&[&out, &err]);
                bail!("agents: cannot run {}: {error}", hermes.display());
            }
        }
    };
    let said = fs::read_to_string(&out)
        .with_context(|| format!("agents: cannot read hermes {doing}'s output"))?;
    let errs = fs::read_to_string(&err)
        .with_context(|| format!("agents: cannot read hermes {doing}'s error"))?;
    clear(&[&out, &err]);
    if !status.success() {
        bail!(
            "agents: hermes {doing} {name} failed: {status}: {}",
            errs.trim()
        );
    }
    log::debug!(
        "agents: hermes {} {name}: {}",
        if add { "enabled" } else { "removed" },
        said.trim()
    );
    Ok(())
}

/// Removes what `run` spilled.
fn clear(paths: &[&Path]) {
    for path in paths {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => log::warn!("agents: cannot remove {}: {error}", path.display()),
        }
    }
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
