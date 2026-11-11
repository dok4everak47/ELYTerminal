//! What is left running in the background, read from `ps` and grouped by what it does.

use std::path::Path;

/// One process `ps` named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    pub command: String,
}

/// What a process does, as the Background window groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Agent,
    DevServer,
    Database,
    Browser,
    Logs,
    Watcher,
    Vm,
    Service,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Agent => "Agent sessions",
            Self::DevServer => "Dev servers",
            Self::Database => "Databases",
            Self::Browser => "Browser automation",
            Self::Logs => "Log followers",
            Self::Watcher => "Watchers",
            Self::Vm => "Virtual machines",
            Self::Service => "Login services",
        }
    }

    /// The order the groups stand in.
    pub fn rank(self) -> u8 {
        match self {
            Self::Agent => 0,
            Self::DevServer => 1,
            Self::Database => 2,
            Self::Browser => 3,
            Self::Logs => 4,
            Self::Watcher => 5,
            Self::Vm => 6,
            Self::Service => 7,
        }
    }
}

/// Reads `ps -axo pid=,ppid=,command=` lines; short or broken rows pass by.
pub fn parse(output: &str) -> Vec<Process> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse().ok()?;
            let ppid = fields.next()?.parse().ok()?;
            let command = fields.collect::<Vec<_>>().join(" ");
            (!command.is_empty()).then_some(Process { pid, ppid, command })
        })
        .collect()
}

/// The executable's own name, without its path.
pub fn name(command: &str) -> &str {
    let exe = command.split_whitespace().next().unwrap_or("");
    Path::new(exe)
        .file_name()
        .and_then(|part| part.to_str())
        .unwrap_or(exe)
}

/// What a process is, none for this app, the system, and ordinary GUI apps.
pub fn classify(command: &str) -> Option<Kind> {
    let lower = command.to_lowercase();
    let exe = lower.split_whitespace().next().unwrap_or("");
    let plain = name(&lower).to_string();
    let has = |needles: &[&str]| needles.iter().any(|needle| lower.contains(needle));
    if exe.starts_with("/system/")
        || exe.starts_with("/usr/libexec/")
        || exe.starts_with("/usr/sbin/")
        || lower.contains("terminai.app/")
        || lower.contains("ghostty.app/contents/macos/ghostty")
    {
        return None;
    }
    if has(&[
        "limactl hostagent",
        "limactl usernet",
        "/_lima/",
        "colima",
        "qemu-system",
        "vpnkit",
        "com.docker.backend",
    ]) {
        return Some(Kind::Vm);
    }
    if has(&[
        "playwright",
        "puppeteer",
        "chrome-headless",
        "--headless",
        "--remote-debugging-port",
        "chromedriver",
        "geckodriver",
        "ms-playwright",
    ]) {
        return Some(Kind::Browser);
    }
    if exe.contains(".app/contents/") {
        return None;
    }
    if has(&[
        "tail -f",
        "logs -f",
        "logs --follow",
        "wrangler tail",
        "vercel logs",
        "kubectl logs",
    ]) {
        return Some(Kind::Logs);
    }
    if has(&["app-server daemon", " daemon pid-update", "--daemon"]) {
        return Some(Kind::Service);
    }
    if plain == "claude"
        || has(&[
            "@anthropic-ai/claude-code",
            "/claude-code/cli",
            ".local/bin/claude",
        ])
    {
        return Some(Kind::Agent);
    }
    const AGENTS: &[&str] = &[
        "codex",
        "aider",
        "gemini",
        "opencode",
        "goose",
        "hermes",
        "agy",
        "copilot",
        "droid",
        "kiro-cli",
        "cursor-agent",
        "amp",
        "crush",
        "qwen",
        "kimi",
        "vibe",
    ];
    if AGENTS.contains(&plain.as_str()) || has(&["/codex app-server", "codex-cli", "@openai/codex"])
    {
        return Some(Kind::Agent);
    }
    const DATABASES: &[&str] = &[
        "mysqld",
        "postgres",
        "redis-server",
        "mongod",
        "memcached",
        "clickhouse",
        "minio",
        "mariadbd",
    ];
    if DATABASES.contains(&plain.as_str()) || has(&["elasticsearch"]) {
        return Some(Kind::Database);
    }
    if has(&["--watch", " watch ", "nodemon", "cargo watch", "chokidar"]) && !has(&[" dev"]) {
        return Some(Kind::Watcher);
    }
    const SERVERS: &[&str] = &[
        "next dev",
        "next-server",
        "vite",
        "webpack serve",
        "webpack-dev-server",
        "wrangler dev",
        "workerd serve",
        "astro dev",
        "remix dev",
        "nuxt dev",
        "react-scripts start",
        "npm run dev",
        "npm run start",
        "pnpm dev",
        "pnpm run dev",
        "yarn dev",
        "bun dev",
        "bun run dev",
        "functions serve",
        "supabase start",
        "http.server",
        "uvicorn",
        "flask run",
        "rails s",
        "rails server",
        "artisan serve",
        "hugo server",
        "jekyll serve",
        "expo start",
        "storybook",
        "firebase emulators",
        "vercel dev",
        "netlify dev",
        "deno task dev",
        "turbo dev",
        "turbo run dev",
    ];
    if has(SERVERS) {
        return Some(Kind::DevServer);
    }
    None
}

/// The processes that have a kind, grouped and sorted by kind then name.
pub fn grouped(processes: &[Process]) -> Vec<(Kind, Vec<Process>)> {
    let mut out: Vec<(Kind, Vec<Process>)> = Vec::new();
    for process in processes {
        let Some(kind) = classify(&process.command) else {
            continue;
        };
        if let Some((_, rows)) = out.iter_mut().find(|(group, _)| *group == kind) {
            rows.push(process.clone());
        } else {
            out.push((kind, vec![process.clone()]));
        }
    }
    for (_, rows) in &mut out {
        rows.sort_by(|a, b| {
            name(&a.command)
                .cmp(name(&b.command))
                .then(a.pid.cmp(&b.pid))
        });
    }
    out.sort_by_key(|(kind, _)| kind.rank());
    out
}

/// The command `ps` reads, per platform.
pub fn args() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["-axo", "pid=,ppid=,command="]
    } else {
        &["-eo", "pid=,ppid=,command="]
    }
}
