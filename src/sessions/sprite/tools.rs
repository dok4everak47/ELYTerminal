//! The tool each agent names, and the mood it puts the critter in.

use super::{Mood, Record};

/// The tools that read, write and run, as Claude Code, Codex and Hermes name them.
const READS: &[&str] = &[
    "Glob",
    "Grep",
    "LS",
    "NotebookRead",
    "Read",
    "ToolSearch",
    "WebFetch",
    "WebSearch",
    "list_directory",
    "read_file",
    "read_terminal",
    "read_window_below",
    "search_files",
    "session_search",
    "skill_view",
    "skills_list",
    "video_analyze",
    "vision_analyze",
    "web_extract",
    "web_search",
];
/// Browser tools that read the page rather than act on it.
const BROWSER_READS: &[&str] = &[
    "browser_console",
    "browser_get_images",
    "browser_snapshot",
    "browser_vision",
];
/// Kanban tools that read the board rather than change it.
const KANBAN_READS: &[&str] = &["kanban_attachments", "kanban_list", "kanban_show"];
const WRITES: &[&str] = &[
    "Edit",
    "MultiEdit",
    "NotebookEdit",
    "Write",
    "apply_patch",
    "patch",
    "skill_manage",
    "write_file",
];
const SHELLS: &[&str] = &[
    "Bash",
    "BashOutput",
    "browser_exec",
    "close_terminal",
    "computer_use",
    "cronjob_manage",
    "delegate_task",
    "exec_command",
    "execute_code",
    "image_generate",
    "local_shell",
    "process_manage",
    "shell",
    "terminal",
    "text_to_speech",
    "video_generate",
    "set_theme",
    "show_tip",
    "annotate_preview",
];

/// The first word of the shown record's message: the tool a hook named, a failure aside.
pub(super) fn tool(record: Option<&Record>) -> &str {
    let msg = record
        .and_then(|record| record.msg.as_deref())
        .unwrap_or_default();
    let head = msg.split(':').next().unwrap_or_default().trim();
    head.strip_suffix(" failed").unwrap_or(head)
}

/// The mood a working tool puts the critter in.
pub(super) fn mood(name: &str) -> Mood {
    if READS.contains(&name) {
        Mood::Reading
    } else if WRITES.contains(&name) {
        Mood::Editing
    } else if SHELLS.contains(&name) {
        Mood::Running
    } else if name.starts_with("browser_") {
        if BROWSER_READS.contains(&name) {
            Mood::Reading
        } else {
            Mood::Running
        }
    } else if name.starts_with("vision_") {
        Mood::Reading
    } else if name.starts_with("kanban_") {
        if KANBAN_READS.contains(&name) {
            Mood::Reading
        } else {
            Mood::Editing
        }
    } else {
        Mood::Thinking
    }
}
