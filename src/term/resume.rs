//! OSC 7577: the command a program asks to be brought back with, verified against the token its terminal gave it.

use std::path::Path;

use anyhow::{Context as _, bail};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::drop::{self, Quote};

#[cfg(test)]
mod tests;

/// The longest report accepted; the spec asks for 2048 at least, and the scanner holds 4096.
pub const LONGEST: usize = 4096;

/// How far a report's clock may stand from the terminal's, in seconds.
const WINDOW: u64 = 60;

/// The most elements a resume command may hold.
const ARGV: usize = 64;

/// A resume command, as a program reported it and the terminal accepted it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Report {
    /// The process the command brings back.
    pub pid: u32,
    /// The program and its arguments, each its own element.
    pub argv: Vec<String>,
    /// The folder to start it in, absolute.
    pub cwd: Option<String>,
}

/// What a verified report asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verified {
    /// Bring the program back with this.
    Record(Report),
    /// Forget the record this pid had.
    Clear { pid: u32 },
}

/// The token a fresh session hands its programs, 256 random bits in `[A-Za-z0-9_-]`.
pub fn token() -> anyhow::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes)
        .map_err(|error| anyhow::anyhow!("resume: no random source for the token: {error}"))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

/// A report `body` (without its `7577;`) verified against `token`, read at `now`.
pub fn verify(body: &[u8], token: &str, now: u64) -> anyhow::Result<Verified> {
    anyhow::ensure!(body.len() <= LONGEST, "the report is over {LONGEST} bytes");
    let text = std::str::from_utf8(body).context("the report is not UTF-8")?;
    let at = text.rfind(":mac=").context("the report names no mac")?;
    let mac = &text[at + 5..];
    anyhow::ensure!(mac.len() == 64, "the mac is not 64 hex digits");
    anyhow::ensure!(
        mac.bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
        "the mac is not lowercase hex"
    );
    let mut hasher = Sha256::new();
    hasher.update(&body[..at]);
    hasher.update(b":");
    hasher.update(token.as_bytes());
    let want = hex(&hasher.finalize());
    anyhow::ensure!(mac == want, "the mac does not match the token");

    let mut pid = None;
    let mut time = None;
    let mut clear = false;
    let mut argv = None;
    let mut cwd = None;
    let mut need: Vec<&str> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for pair in text[..at].split(':') {
        let (key, value) = pair
            .split_once('=')
            .with_context(|| format!("{pair:?} names no value"))?;
        anyhow::ensure!(
            !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_lowercase()),
            "{key:?} is no key"
        );
        anyhow::ensure!(!seen.contains(&key), "{key} repeats");
        seen.push(key);
        anyhow::ensure!(
            value
                .bytes()
                .all(|byte| { byte.is_ascii_alphanumeric() || b"_.,+/=-".contains(&byte) }),
            "{key}'s value holds a byte the protocol does not name"
        );
        match key {
            "pid" => {
                anyhow::ensure!(!value.starts_with('0'), "the pid starts with a zero");
                let parsed = value.parse::<u32>().context("the pid is no process")?;
                anyhow::ensure!(
                    parsed <= i32::MAX as u32,
                    "the pid {parsed} is past what a process number holds"
                );
                pid = Some(parsed);
            }
            "time" => {
                anyhow::ensure!(!value.starts_with('0'), "the time starts with a zero");
                time = Some(value.parse::<u64>().context("the time is no number")?)
            }
            "clear" => {
                anyhow::ensure!(value == "1", "clear is {value:?}, not 1");
                clear = true;
            }
            "argv" => argv = Some(argv_of(value)?),
            "cwd" => cwd = Some(path_of(value)?),
            "need" => {
                need = value.split(',').collect();
                anyhow::ensure!(need.iter().all(|key| !key.is_empty()), "need names no key");
            }
            _ => {}
        }
    }
    let (Some(pid), Some(time)) = (pid, time) else {
        bail!("the report names no pid or time");
    };
    anyhow::ensure!(
        future_or_past(time, now),
        "the report's time {time} stands past the {WINDOW}-second window from {now}"
    );
    for key in need {
        anyhow::ensure!(
            ["pid", "time", "argv", "cwd", "clear", "need", "mac"].contains(&key),
            "the report needs {key}, which this terminal does not read"
        );
    }
    if clear {
        anyhow::ensure!(argv.is_none(), "a report clears and resumes at once");
        return Ok(Verified::Clear { pid });
    }
    let argv = argv.context("the report names no argv")?;
    Ok(Verified::Record(Report { pid, argv, cwd }))
}

/// Lowercase hex, as the protocol writes a mac.
fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

impl Report {
    /// Whether the report still names a program and one line of arguments.
    pub fn check(&self) -> anyhow::Result<()> {
        anyhow::ensure!(!self.argv.is_empty(), "a resume report names no program");
        anyhow::ensure!(
            !self.argv[0].is_empty(),
            "a resume report names an empty program"
        );
        anyhow::ensure!(
            self.pid > 0 && self.pid <= i32::MAX as u32,
            "the pid {} is no process",
            self.pid
        );
        anyhow::ensure!(
            self.argv.len() <= ARGV,
            "a resume report holds over {ARGV} arguments"
        );
        for arg in &self.argv {
            anyhow::ensure!(
                !arg.chars().any(control),
                "an argument holds a control character"
            );
        }
        anyhow::ensure!(
            !self.argv[0].starts_with('-')
                && (Path::new(&self.argv[0]).is_absolute() || !self.argv[0].contains('/')),
            "the program {:?} is no absolute path or bare name",
            self.argv[0]
        );
        if let Some(cwd) = &self.cwd {
            anyhow::ensure!(
                !cwd.chars().any(control),
                "the cwd holds a control character"
            );
            anyhow::ensure!(Path::new(cwd).is_absolute(), "the cwd {cwd:?} is relative");
        }
        Ok(())
    }
}

/// Whether `time` lies within the window around `now`.
fn future_or_past(time: u64, now: u64) -> bool {
    time.abs_diff(now) <= WINDOW
}

/// The arguments a base64 `value` holds, each one text with no control character.
fn argv_of(value: &str) -> anyhow::Result<Vec<String>> {
    let elements: Vec<&str> = value.split(',').collect();
    anyhow::ensure!(
        elements.len() <= ARGV,
        "the argv holds over {ARGV} elements"
    );
    let mut argv = Vec::with_capacity(elements.len());
    for (at, element) in elements.iter().enumerate() {
        let text = decode(element).context("an argument is not base64")?;
        anyhow::ensure!(at > 0 || !text.is_empty(), "the program's name is empty");
        anyhow::ensure!(
            !text.chars().any(control),
            "an argument holds a control character"
        );
        if at == 0 {
            let path = Path::new(&text);
            anyhow::ensure!(
                !text.starts_with('-') && (path.is_absolute() || !text.contains('/')),
                "the program {text:?} is no absolute path or bare name"
            );
        }
        argv.push(text);
    }
    anyhow::ensure!(!argv.is_empty(), "the argv is empty");
    Ok(argv)
}

/// The absolute folder a base64 `value` holds.
fn path_of(value: &str) -> anyhow::Result<String> {
    let text = decode(value).context("the cwd is not base64")?;
    anyhow::ensure!(
        !text.chars().any(control),
        "the cwd holds a control character"
    );
    anyhow::ensure!(
        Path::new(&text).is_absolute(),
        "the cwd {text:?} is relative"
    );
    Ok(text)
}

/// A base64 value, its padding optional.
fn decode(value: &str) -> anyhow::Result<String> {
    let bytes = STANDARD
        .decode(value)
        .or_else(|_| STANDARD_NO_PAD.decode(value))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(value))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(value))?;
    String::from_utf8(bytes).context("it is not UTF-8")
}

/// Whether `arg` holds a character the protocol refuses in a command or folder.
fn control(arg: char) -> bool {
    matches!(arg, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// The process group `pid` runs in, none when it is gone or another user owns it.
pub fn group(pid: u32) -> Option<i32> {
    // SAFETY: getpgid only reads the process table.
    let group = unsafe { libc::getpgid(pid as i32) };
    (group > 0).then_some(group)
}

/// The line a shell reads to bring `report` back, `cd`ing first when it names a folder.
pub fn command(report: &Report, quote: Quote) -> String {
    let mut line = String::new();
    if let Some(cwd) = &report.cwd {
        if quote == Quote::PowerShell {
            line.push_str("Set-Location -LiteralPath ");
            line.push_str(&drop::word(cwd, quote));
            line.push_str("; if ($?) { ");
        } else {
            line.push_str("cd ");
            line.push_str(&drop::word(cwd, quote));
            line.push_str(" && ");
        }
    }
    for (at, arg) in report.argv.iter().enumerate() {
        if at > 0 {
            line.push(' ');
        }
        line.push_str(&drop::word(arg, quote));
    }
    if report.cwd.is_some() && quote == Quote::PowerShell {
        line.push_str(" }");
    }
    line
}
