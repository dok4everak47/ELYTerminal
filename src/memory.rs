//! The memory panel: what the agents remember about the shown folder.

use std::path::{Path, PathBuf};

use ely_gpui_component::editor::{CodeEditor, EditorEvent};
use gpui::{AppContext, Context, Entity, Subscription, Task, Window};

#[cfg(test)]
mod tests;
mod view;

/// The instruction files an agent loads every session, in the project.
const INSTRUCTIONS: [&str; 4] = [
    "AGENTS.md",
    "CLAUDE.md",
    "CLAUDE.local.md",
    ".claude/CLAUDE.md",
];

/// Where a note comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Instructions,
    Claude,
}

impl Source {
    /// The group's heading.
    pub fn title(self) -> &'static str {
        match self {
            Self::Instructions => "Instruction files",
            Self::Claude => "Claude Code remembers",
        }
    }
}

/// One note the agents keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub source: Source,
    pub path: PathBuf,
    pub title: String,
    pub summary: String,
    /// Claude's note type, or the file's role.
    pub kind: String,
    /// The whole file, what gets edited.
    pub raw: String,
}

/// The memory panel's state.
pub struct Memory {
    folder: Option<PathBuf>,
    notes: Vec<Note>,
    reading: Option<Task<()>>,
    /// The note being edited, and its editor.
    open: Option<Entity<CodeEditor>>,
    /// The note the editor holds.
    editing: Option<Note>,
    /// What the editor holds now, since its last save.
    dirty: Option<String>,
    _typed: Option<Subscription>,
}

impl Default for Memory {
    /// The panel starts empty; the folder comes with the shown session.
    fn default() -> Self {
        Self {
            folder: None,
            notes: Vec::new(),
            reading: None,
            open: None,
            editing: None,
            dirty: None,
            _typed: None,
        }
    }
}

impl Memory {
    /// Shows the folder's notes, read off the main thread; an older read never overwrites a newer folder's.
    pub fn show(&mut self, folder: &Path, cx: &mut Context<Self>) {
        // A folder reports itself at every prompt: the note being written stays open until the folder changes.
        let same = self.folder.as_deref() == Some(folder);
        if same && self.editing.is_some() {
            return;
        }
        let folder = folder.to_path_buf();
        self.folder = Some(folder.clone());
        self.close(cx);
        let asked = folder.clone();
        let read = cx.background_spawn(async move { read(&asked) });
        self.reading = Some(cx.spawn(async move |memory, cx| {
            let notes = read.await;
            memory
                .update(cx, |memory, cx| {
                    memory.reading = None;
                    if memory.folder.as_deref() == Some(folder.as_path()) {
                        memory.notes = notes;
                    } else {
                        log::debug!("memory: a read of a folder since left is dropped");
                    }
                    cx.notify();
                })
                .ok();
        }));
    }

    /// Opens `note` for editing in a code editor.
    pub fn open(&mut self, note: &Note, window: &mut Window, cx: &mut Context<Self>) {
        let editor = cx.new(|cx| CodeEditor::new(note.raw.clone(), window, cx));
        let typed = cx.subscribe(&editor, |memory, editor, event: &EditorEvent, cx| {
            if let EditorEvent::Changed = event {
                memory.dirty = Some(editor.read(cx).text().to_string());
                cx.notify();
            }
        });
        self.dirty = None;
        self.open = Some(editor);
        self.editing = Some(note.clone());
        self._typed = Some(typed);
        cx.notify();
    }

    /// Saves the editor's text back to the note's file.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        let (Some(note), Some(text)) = (self.editing.clone(), self.dirty.clone()) else {
            return;
        };
        log::info!("memory: {} saved", note.path.display());
        let (path, written) = (note.path.clone(), text.clone());
        self.dirty = None;
        cx.background_spawn(async move {
            if let Err(error) = std::fs::write(&path, &written) {
                log::error!("memory: {} did not save: {error}", path.display());
            }
        })
        .detach();
        if let Some(note) = self.editing.as_mut() {
            note.raw = text;
        }
        cx.notify();
    }

    /// Closes the editor.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open.take().is_some()
            || self.editing.take().is_some()
            || self.dirty.take().is_some()
        {
            self._typed = None;
            cx.notify();
        }
    }
}

/// Reads the folder's instruction files and Claude's notes; whatever fails passes by, logged.
fn read(folder: &Path) -> Vec<Note> {
    let mut notes = Vec::new();
    for name in INSTRUCTIONS {
        let path = folder.join(name);
        match std::fs::read_to_string(&path) {
            Ok(raw) => {
                let (title, summary, kind, _) = parse(&raw, &stem(name));
                notes.push(Note {
                    source: Source::Instructions,
                    path,
                    title,
                    summary,
                    kind,
                    raw,
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => log::debug!("memory: {} did not read: {error}", path.display()),
        }
    }
    for note in claude(folder) {
        notes.push(note);
    }
    notes
}

/// Claude Code's notes for `folder`: `~/.claude/projects/<encoded>/memory/*.md`, one fact per file.
fn claude(folder: &Path) -> Vec<Note> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let memory = home
        .join(".claude/projects")
        .join(encoded(folder))
        .join("memory");
    let Ok(entries) = std::fs::read_dir(&memory) else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    let mut files: Vec<_> = entries.filter_map(|entry| entry.ok()).collect();
    files.sort_by_key(|entry| entry.file_name());
    for entry in files {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "md") {
            continue;
        }
        match std::fs::read_to_string(&path) {
            Ok(raw) => {
                let (title, summary, kind, _) =
                    parse(&raw, &stem(&entry.file_name().to_string_lossy()));
                notes.push(Note {
                    source: Source::Claude,
                    path,
                    title,
                    summary,
                    kind,
                    raw,
                });
            }
            Err(error) => log::debug!("memory: {} did not read: {error}", path.display()),
        }
    }
    notes
}

/// The folder's name in Claude Code's projects folder: the path with its slashes dashed.
fn encoded(folder: &Path) -> String {
    folder.display().to_string().replace('/', "-")
}

/// A note's title, summary, kind and body: Claude's `---` header when there is one, else the first heading and line.
fn parse(raw: &str, fallback: &str) -> (String, String, String, String) {
    if let Some(rest) = raw.strip_prefix("---\n")
        && let Some(at) = rest.find("\n---")
    {
        let (header, body) = rest.split_at(at);
        let body = body.trim_start_matches("\n---").trim_start_matches('\n');
        let value = |key: &str| {
            header
                .lines()
                .find_map(|line| line.strip_prefix(&format!("{key}: ")))
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        let title = value("name");
        let kind = value("type");
        let kind = if kind.is_empty() {
            "note".to_string()
        } else {
            kind
        };
        return (
            if title.is_empty() {
                fallback.to_string()
            } else {
                title
            },
            value("description"),
            kind,
            body.to_string(),
        );
    }
    let mut lines = raw.lines();
    let title = lines
        .find_map(|line| line.strip_prefix("# "))
        .unwrap_or(fallback)
        .trim()
        .to_string();
    let summary = raw
        .lines()
        .skip(1)
        .find(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .unwrap_or_default()
        .trim()
        .to_string();
    (title, summary, "note".to_string(), raw.to_string())
}

/// The file's name without `.md`.
fn stem(name: &str) -> String {
    name.strip_suffix(".md").unwrap_or(name).to_string()
}
