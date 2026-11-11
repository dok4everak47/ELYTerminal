//! Reads `ollama list` and `ollama ps` tables.

/// One model row from `ollama list` or `ollama ps`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: String,
    /// The size column, as ollama wrote it.
    pub size: String,
    /// The rest of the row: when it changed, or its processor and how long it stays.
    pub rest: String,
}

/// The columns a line holds, split at tabs where it has any, else at spaces.
fn columns(line: &str) -> Vec<&str> {
    if line.contains('\t') {
        line.split('\t').map(str::trim).collect()
    } else {
        line.split_whitespace().collect()
    }
}

/// Reads a table: its header names the columns, so the size and what follows come from it.
pub fn rows(output: &str) -> Vec<Model> {
    let mut size_at = 2;
    let mut out = Vec::new();
    for line in output.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        let cols = columns(line);
        let Some(name) = cols.first().copied().filter(|name| !name.is_empty()) else {
            continue;
        };
        if name.eq_ignore_ascii_case("name") {
            if let Some(at) = cols.iter().position(|col| col.eq_ignore_ascii_case("size")) {
                size_at = at;
            }
            continue;
        }
        let size = cols.get(size_at).copied().unwrap_or("").to_string();
        let rest = cols
            .get(size_at + 1..)
            .map(|tail| tail.join(" "))
            .unwrap_or_default();
        out.push(Model {
            name: name.to_string(),
            size,
            rest,
        });
    }
    out
}

/// The installed models less the ones already loaded, so no name shows twice.
pub fn shown(loaded: &[Model], installed: &[Model]) -> Vec<Model> {
    installed
        .iter()
        .filter(|model| !loaded.iter().any(|on| on.name == model.name))
        .cloned()
        .collect()
}
