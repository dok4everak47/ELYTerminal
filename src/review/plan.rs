//! What a restore would change: the files it puts back, and the newer ones it leaves.

/// A restore's plan: what goes back to the checkpoint, and what is newer and stays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub restored: Vec<String>,
    pub newer: Vec<String>,
}

impl Plan {
    /// Whether the checkpoint already matches the working tree.
    pub fn nothing_to_do(&self) -> bool {
        self.restored.is_empty()
    }

    /// How many files a restore rewrites.
    pub fn count(&self) -> usize {
        self.restored.len()
    }
}

/// Reads `git diff --name-status <tree>`: a path added since the checkpoint stays, the rest go back.
pub fn read(output: &str) -> Plan {
    let mut plan = Plan::default();
    for line in output.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split('\t');
        let Some(status) = fields.next() else {
            continue;
        };
        let Some(path) = fields.next() else { continue };
        if path.is_empty() {
            continue;
        }
        if status.starts_with('A') {
            plan.newer.push(path.to_string());
        } else {
            plan.restored.push(path.to_string());
        }
    }
    plan
}

/// The paths a restored tree still differs on; a restore converged when only the newer ones remain.
pub fn converged(after: &str, plan: &Plan) -> bool {
    after
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .all(|path| plan.newer.iter().any(|newer| newer == path))
}

/// The question a restore asks, naming what it rewrites and what it leaves.
pub fn question(plan: &Plan) -> String {
    let restored = plan.count();
    let newer = plan.newer.len();
    match (restored, newer) {
        (0, 0) => "This checkpoint already matches the folder.".to_string(),
        (n, 0) => format!("Put {n} {} back as they were at this checkpoint?", files(n)),
        (n, 1) => format!(
            "Put {n} {} back as they were at this checkpoint? 1 file newer than it stays.",
            files(n)
        ),
        (n, m) => format!(
            "Put {n} {} back as they were at this checkpoint? {m} files newer than it stay.",
            files(n)
        ),
    }
}

/// `file` or `files`.
fn files(count: usize) -> &'static str {
    if count == 1 { "file" } else { "files" }
}

/// The first few paths, so the question names what it touches.
pub fn preview(plan: &Plan, most: usize) -> String {
    let mut lines: Vec<&str> = plan
        .restored
        .iter()
        .take(most)
        .map(String::as_str)
        .collect();
    if plan.restored.len() > most {
        lines.push("…");
    }
    lines.join("\n")
}
