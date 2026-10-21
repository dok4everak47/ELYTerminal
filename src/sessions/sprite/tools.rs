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
    "feishu_doc_read",
    "feishu_drive_list_comment_replies",
    "feishu_drive_list_comments",
    "list_directory",
    "read_file",
    "read_terminal",
    "read_window_below",
    "search_files",
    "session_search",
    "skill_view",
    "skills_list",
    "a2a_discover",
    "a2a_history",
    "a2a_list",
    "video_analyze",
    "vision_analyze",
    "web_extract",
    "web_search",
    "x_search",
    "yb_query_group_info",
    "yb_query_group_members",
    "yb_search_sticker",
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
    "memory",
    "patch",
    "skill_manage",
    "todo_list",
    "write_file",
];
const SHELLS: &[&str] = &[
    "Bash",
    "BashOutput",
    "a2a_call",
    "a2a_orchestrate",
    "annotate_preview",
    "browser_exec",
    "close_terminal",
    "computer_use",
    "cronjob",
    "cronjob_manage",
    "delegate_task",
    "desktop_preview",
    "discord",
    "discord_admin",
    "desktop_project",
    "drive_preview",
    "exec_command",
    "execute_code",
    "feishu_drive_add_comment",
    "feishu_drive_reply_comment",
    "focus_pane",
    "gui_tour",
    "image_generate",
    "local_shell",
    "manage_catalog",
    "manage_connections",
    "process_manage",
    "react_to_message",
    "set_theme",
    "setup_beat",
    "shell",
    "show_tip",
    "terminal",
    "text_to_speech",
    "video_generate",
    "xai_video_edit",
    "xai_video_extend",
    "yb_send_dm",
    "yb_send_sticker",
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
