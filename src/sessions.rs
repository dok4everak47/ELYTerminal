use std::{
    collections::HashSet,
    path::{MAIN_SEPARATOR, Path, PathBuf},
    time::{Duration, Instant},
};

use ely_gpui_component::theme::ActiveTheme;
use gpui::{App, Entity, SharedString, Subscription, Task};

use crate::{
    git,
    term::{Agent, Kind, Record, Records, State, TerminalView},
    workspace::TITLE,
};

pub mod accent;
pub mod groups;
pub mod orb;
mod pending;
pub mod row;
pub mod sprite;
pub(crate) mod status;
pub(crate) mod title;

pub use accent::Accent;
use orb::Look;

/// How long the unseen dot is lit, then dark.
const BLINK: Duration = Duration::from_millis(500);

/// A program on its own terminal, as the sessions column lists it.
pub struct Session {
    pub terminal: Entity<TerminalView>,
    /// The program's title, cleaned of the glyphs an agent leads it with; empty while it names none.
    pub title: String,
    /// A title the user gave it, which the program's title does not replace.
    pub custom: Option<String>,
    /// The folder it reports, else the one it started in.
    pub folder: PathBuf,
    /// Its shell has integration, or it reported a folder anyway.
    pub reports: bool,
    /// A bell rang while it was hidden.
    pub bell: bool,
    /// The command a program asked to be resumed with, while it runs.
    pub resume: Option<crate::term::resume::Report>,
    /// It finished while another session was shown.
    pub unseen: bool,
    /// When it finished unseen.
    pub unseen_at: Instant,
    /// It started waiting on the user while hidden.
    pub waiting: bool,
    /// The colour its row wears, if any.
    pub accent: Option<Accent>,
    /// Pinned above the unpinned, as Tellurion's sidebar does.
    pub pinned: bool,
    /// Whether the pointer is over its row, which shows the chip.
    pub hovered: bool,
    /// The look its mark shows, and since when.
    pub look: Option<(Look, Instant)>,
    /// The agent and mood its critter shows, and since when.
    pub mood: Option<(Agent, sprite::Mood, Instant)>,
    /// When it opened, which its default figure moves from.
    pub opened: Instant,
    /// Its folder in git: the branch and the lines it changed, once read.
    pub summary: Option<git::Summary>,
    /// The files it has changed in git, once read; none while unread or no work tree. Compared across a group's sessions to flag edits to one file at once.
    pub files: Option<HashSet<PathBuf>>,
    /// The read of that summary, held while it runs.
    pub reading: Task<()>,
    pub _events: Subscription,
}

impl Session {
    /// The title its row and the window wear: the user's, else the agent's where the program's is the launcher's, else the program's, else the app's name.
    pub fn display_title(&self, cx: &App) -> &str {
        title::displayed(
            self.custom.as_deref(),
            &self.title,
            TITLE,
            status::agent(self, cx),
        )
    }

    /// The work tree it stands in: its repository's own work tree, or its folder outside Git, which its frame holds it in.
    pub fn worktree(&self) -> &Path {
        self.summary
            .as_ref()
            .map_or(self.folder.as_path(), |summary| summary.root.as_path())
    }

    /// Notes that it finished while another session was shown, so its dot blinks until it is.
    pub fn mark_unseen(&mut self, now: Instant) {
        self.unseen = true;
        self.unseen_at = now;
    }

    /// Whether its unseen dot is lit at `now`.
    pub fn unseen_lit(&self, now: Instant, reduced: bool) -> bool {
        reduced || unseen_lit(now.saturating_duration_since(self.unseen_at))
    }

    /// The look its mark takes from its terminal now.
    pub fn looks(&self, cx: &App) -> Option<Look> {
        let view = self.terminal.read(cx);
        let failed = view.ended().is_some_and(|code| code != 0);
        orb::look(view.records().shown().map(|(_, record)| record), failed)
    }

    /// The look with no status record: a foreground agent still works though it swallows OSC 7501.
    fn idle_look(has_agent: bool) -> Option<Look> {
        has_agent.then_some(Look::Working(None))
    }

    /// Notes the look its mark takes `now`; the step the mark it shows needs, if any.
    pub fn note(&mut self, now: Instant, cx: &App, row: bool, sigil: bool) -> Option<Duration> {
        let shows = self
            .looks(cx)
            .or_else(|| Self::idle_look(status::agent(self, cx).is_some()));
        // A progress report changes the look but not the state the clock times.
        match (self.look, shows) {
            (Some((shown, since)), Some(shows)) if shown.same_state(shows) => {
                self.look = Some((shows, since));
            }
            (_, shows) => self.look = shows.map(|shows| (shows, now)),
        }
        let (look, since) = match self.look {
            Some(shown) => shown,
            None => {
                // No mark at all: the row's default figure still moves.
                let reduced = cx.reduce_motion() || cx.theme().reduced_motion;
                return if row && !reduced {
                    Some(sprite::default_step())
                } else {
                    None
                };
            }
        };
        let elapsed = now.saturating_duration_since(since);
        let record = self
            .terminal
            .read(cx)
            .records()
            .shown()
            .map(|(_, record)| record);
        self.settle_mood(look, elapsed, record, now, cx);
        let critter = self.critter(now, cx);
        let reduced = cx.reduce_motion() || cx.theme().reduced_motion;
        let step = if row {
            if let Some((agent, mood, shown)) = critter {
                if reduced {
                    sprite::wake(look, elapsed, sigil)
                } else {
                    sprite::step(agent, mood, shown)
                }
            } else if orb::moves(look, elapsed) {
                Some(orb::STEP)
            } else {
                None
            }
        } else if !sigil || critter.is_none() {
            None
        } else {
            // The sigil speaks for this agent even with its row folded away, on the sigil's own clock.
            let beat = crate::workspace::sigil::FRAME;
            match look {
                Look::Done => {
                    let left = crate::workspace::sigil::FLARE.saturating_sub(elapsed);
                    if left.is_zero() {
                        None
                    } else if reduced {
                        Some(left)
                    } else {
                        Some(beat)
                    }
                }
                Look::Working(_) | Look::Waiting | Look::Error if !reduced => Some(beat),
                _ => None,
            }
        };
        // A settled mark's animation ends, but its clock still ages to its next reading.
        let clock = (row && matches!(look, Look::Error | Look::Done | Look::Idle))
            .then(|| title::clock_wake(elapsed));
        let step = match (step, clock) {
            (Some(step), Some(clock)) => Some(step.min(clock)),
            (step, clock) => step.or(clock),
        };
        if !row || !self.unseen {
            return step;
        }
        let blink = unseen_wake(now.saturating_duration_since(self.unseen_at), reduced);
        match (step, blink) {
            (Some(step), Some(blink)) => Some(step.min(blink)),
            (step, blink) => step.or(blink),
        }
    }

    /// Keys the critter's film by agent and mood, as the source keys its strips: either one changing starts it.
    fn settle_mood(
        &mut self,
        look: Look,
        elapsed: Duration,
        record: Option<&Record>,
        now: Instant,
        cx: &App,
    ) {
        let held = self.mood;
        self.mood = status::agent(self, cx)
            .map(|agent| sprite::clock(held, agent, sprite::Mood::of(look, elapsed, record), now));
    }

    /// The agent its row shows and the mood it is in, with how long that mood has shown.
    pub fn critter(&self, now: Instant, cx: &App) -> Option<(Agent, sprite::Mood, Duration)> {
        let agent = status::agent(self, cx)?;
        let (held, mood, since) = self.mood?;
        (held == agent).then(|| (agent, mood, now.saturating_duration_since(since)))
    }
}

/// The most records hover lists, and the most characters it shows of each part.
const LISTED: usize = 10;
const SHORT: usize = 120;

/// `folder` as a row shows it: the home folder as `~`, on one line.
pub fn shown(folder: &Path, home: Option<&Path>) -> String {
    let shown = match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~{MAIN_SEPARATOR}{}", rest.display()),
        None => folder.display().to_string(),
    };
    one_line(&shown)
}

/// `text` on one line, as gpui shapes labels: each control character as its picture, `␊` for a newline.
pub fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\0'..='\x1f' => char::from_u32(0x2400 + c as u32).expect("a control picture"),
            '\x7f' => '\u{2421}',
            c => c,
        })
        .collect()
}

/// The session shown once session `closed` of `left + 1` is gone, `active` having been shown.
pub fn after_close(active: usize, closed: usize, left: usize) -> usize {
    if closed < active || active == left {
        active - 1
    } else {
        active
    }
}

/// Whether the unseen dot is lit `since` it was marked.
pub fn unseen_lit(since: Duration) -> bool {
    (since.as_millis() / BLINK.as_millis()).is_multiple_of(2)
}

/// How long until the unseen dot next lights or darkens; none under reduced motion, which leaves it lit.
pub fn unseen_wake(since: Duration, reduced: bool) -> Option<Duration> {
    if reduced {
        return None;
    }
    let half = BLINK.as_millis() as u64;
    Some(Duration::from_millis(
        half - since.as_millis() as u64 % half,
    ))
}

/// What hover shows: a line for each record, ten at most, then a failed command's status.
pub fn hover(records: &Records, failed: Option<i32>) -> Vec<SharedString> {
    let mut lines: Vec<SharedString> = records
        .iter()
        .take(LISTED)
        .map(|(id, record)| line(records, id, record).into())
        .collect();
    let more = records.iter().count().saturating_sub(LISTED);
    if more > 0 {
        lines.push(format!("{more} more").into());
    }
    if let Some(code) = failed {
        lines.push(format!("Last command exited with {code}").into());
    }
    lines
}

/// A record as hover and notifications say it: its state, then its app, title and message.
pub fn line(records: &Records, id: &str, record: &Record) -> String {
    let parts = [
        records.app(id),
        record.title.as_deref(),
        record.msg.as_deref(),
    ];
    let said: Vec<String> = parts.into_iter().flatten().map(plain).collect();
    let state = label(record);
    if said.is_empty() {
        state
    } else {
        format!("{state}: {}", said.join(" · "))
    }
}

/// A record's state, as hover names it.
fn label(record: &Record) -> String {
    match (record.state, record.kind, record.progress) {
        (State::Idle, ..) => "Idle".into(),
        (State::Working, _, Some(value)) => format!("Working, {value}%"),
        (State::Working, ..) => "Working".into(),
        (State::Blocked, Some(Kind::Permission), _) => "Waiting for permission".into(),
        (State::Blocked, Some(Kind::Question), _) => "Waiting for an answer".into(),
        (State::Blocked, Some(Kind::Auth), _) => "Waiting for a login".into(),
        (State::Blocked, None, _) => "Waiting".into(),
        (State::Done, ..) => "Done".into(),
        (State::Error, ..) => "Error".into(),
    }
}

/// A program's text as hover shows it: on one line, 120 characters at most, without what could disguise it.
pub fn plain(text: &str) -> String {
    let kept: String = text.chars().filter(|&c| !invisible(c)).collect();
    let line = one_line(&kept);
    match line.char_indices().nth(SHORT) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line,
    }
}

/// C1 controls, direction controls and invisible formatting; joiners stay, as scripts and emoji need them.
fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{80}'..='\u{9f}'
            | '\u{ad}'
            | '\u{61c}'
            | '\u{180e}'
            | '\u{200b}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_under_home_read_from_a_tilde() {
        let home = PathBuf::from("/Users/ely");
        let shown = |folder: &str| shown(Path::new(folder), Some(&home));
        assert_eq!(shown("/Users/ely"), "~");
        assert_eq!(
            shown("/Users/ely/src/app"),
            format!("~{MAIN_SEPARATOR}src/app")
        );
        assert_eq!(
            shown("/Users/elyse"),
            "/Users/elyse",
            "a sibling is no child"
        );
        assert_eq!(shown("/tmp"), "/tmp");
        assert_eq!(
            shown("/Users/ely/line\nbreak"),
            format!("~{MAIN_SEPARATOR}line␊break")
        );
    }

    #[test]
    fn control_characters_show_as_their_pictures() {
        assert_eq!(one_line("a\nb\tc\rd\0e\u{7f}"), "a␊b␉c␍d␀e␡");
        assert_eq!(one_line("café ✓"), "café ✓", "printable text stays");
    }

    #[test]
    fn an_agent_without_a_status_animates_as_working() {
        // A hidden agent swallows OSC 7501, so it reads as working with no record; a bare shell rests.
        assert_eq!(Session::idle_look(false), None);
        assert_eq!(Session::idle_look(true), Some(Look::Working(None)));
    }

    #[test]
    fn closing_shows_the_next_session_or_keeps_the_shown_one() {
        assert_eq!(after_close(2, 0, 3), 1, "one before it went");
        assert_eq!(after_close(1, 1, 3), 1, "it went: the next one");
        assert_eq!(after_close(3, 3, 3), 2, "the last went: the one before");
        assert_eq!(after_close(1, 2, 3), 1, "one after it went");
    }

    #[test]
    fn hover_shows_a_program_s_text_as_text() {
        assert_eq!(plain("evil\u{202e}txt.exe"), "eviltxt.exe");
        assert_eq!(
            plain("a\u{200b}b\u{feff}c\u{e0041}d\u{85}e\u{2066}f"),
            "abcdef"
        );
        assert_eq!(
            plain("👨\u{200d}💻 two\nlines"),
            "👨\u{200d}💻 two␊lines",
            "joiners stay"
        );
        assert_eq!(plain(&"x".repeat(SHORT)), "x".repeat(SHORT));
        assert_eq!(
            plain(&"é".repeat(SHORT + 1)),
            format!("{}…", "é".repeat(SHORT))
        );
    }

    #[test]
    fn hover_lists_each_record_with_its_app_then_a_failed_command() {
        let record =
            |state: State, kind: Option<Kind>, progress: Option<u8>, texts: [Option<&str>; 3]| {
                let [app, title, msg] = texts.map(|text| text.map(String::from));
                Record {
                    state,
                    kind,
                    progress,
                    app,
                    title,
                    msg,
                    pgrp: None,
                }
            };
        let mut records = Records::default();
        records.report(
            String::new(),
            record(
                State::Working,
                None,
                Some(40),
                [Some("deploy"), None, Some("Deploying")],
            ),
        );
        records.report(
            "eu".into(),
            record(
                State::Blocked,
                Some(Kind::Permission),
                None,
                [None, Some("EU West"), Some("Approve?")],
            ),
        );
        records.report(
            "eu/db".into(),
            record(State::Done, None, None, [Some("db"), None, None]),
        );
        let lines: Vec<String> = hover(&records, Some(2))
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            lines,
            [
                "Working, 40%: deploy · Deploying",
                "Waiting for permission: deploy · EU West · Approve?",
                "Done: db",
                "Last command exited with 2"
            ]
        );
        for at in 0..LISTED {
            records.report(format!("r{at}"), record(State::Idle, None, None, [None; 3]));
        }
        let lines = hover(&records, None);
        assert_eq!(lines.len(), LISTED + 1);
        assert_eq!(lines[LISTED].to_string(), "3 more");
    }

    #[test]
    fn the_unseen_dot_blinks_on_its_half_second_and_lit_under_reduced_motion() {
        assert!(unseen_lit(Duration::ZERO));
        assert!(unseen_lit(Duration::from_millis(499)));
        assert!(!unseen_lit(Duration::from_millis(500)));
        assert!(!unseen_lit(Duration::from_millis(999)));
        assert!(unseen_lit(Duration::from_millis(1000)));
        assert_eq!(
            unseen_wake(Duration::from_millis(100), false),
            Some(Duration::from_millis(400))
        );
        assert_eq!(
            unseen_wake(Duration::from_millis(700), false),
            Some(Duration::from_millis(300))
        );
        assert_eq!(unseen_wake(Duration::from_millis(100), true), None);
    }
}
