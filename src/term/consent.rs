use super::{Kind, Record, Records, State, status::HERDR};

/// How many lines of the screen's foot a permission prompt is looked for in.
pub const LINES: usize = 30;

/// What a permission prompt on screen offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offered {
    /// The first option is "Yes" and the marker is on it, so Enter allows.
    pub allow: bool,
    /// A "No" option is shown, so Escape denies.
    pub deny: bool,
}

/// The bytes that answer it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Allow,
    Deny,
}

impl Answer {
    /// What the program reads: Enter for the selected "Yes", Escape for "No".
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::Allow => b"\r",
            Self::Deny => b"\x1b",
        }
    }
}

/// The record a session is blocked on, if what it waits for may be a permission: OSC 7501 says so, and herdr names no kind, so its blocked agents count too, the screen deciding.
pub fn blocked(records: &Records) -> Option<&Record> {
    let (id, record) = records.shown()?;
    let waits = match record.kind {
        Some(Kind::Permission) => true,
        // herdr names no kind; nothing else may claim a permission it did not name.
        None => id.starts_with(HERDR),
        Some(_) => false,
    };
    (record.state == State::Blocked && waits).then_some(record)
}

/// The permission prompt in `text`, read as Tellurion reads it: narrow on purpose, so prose that merely holds the words is no prompt and no key goes astray.
pub fn offered(text: &str) -> Option<Offered> {
    let lines = foot(text);
    if !waits(&lines) {
        return None;
    }
    // The topmost option decides: only a "Yes" there leaves Enter meaning "allow".
    let (yes, marked) = lines.iter().rev().find_map(|line| option(line))?;
    yes.then_some(Offered {
        allow: marked,
        deny: true,
    })
}

/// Whether the screen still names what "No" would answer, so some permission prompt stands, readable or not.
pub fn waiting_on(text: &str) -> bool {
    waits(&foot(text))
}

/// The screen's foot, newest line first.
fn foot(text: &str) -> Vec<&str> {
    text.lines().rev().take(LINES).collect()
}

/// The lines hold a "No" to answer or a numbered one beside "Esc to cancel".
fn waits(lines: &[&str]) -> bool {
    let says_no = lines.iter().any(|line| {
        line.contains("No, and tell Claude what to do differently")
            || line.contains("No, and tell Codex what to do differently")
    });
    let cancelled = lines.iter().any(|line| line.contains("Esc to cancel"));
    let numbered = lines.iter().any(|line| numbered_no(line));
    says_no || (numbered && cancelled)
}

/// An option line: whether it is a "Yes", and whether the marker is on it.
fn option(line: &str) -> Option<(bool, bool)> {
    let (rest, marked) = marked(line);
    let rest = numbered(rest);
    let word = |wanted: &str| {
        rest.strip_prefix(wanted)
            .is_some_and(|after| !after.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    };
    if word("Yes") {
        return Some((true, marked));
    }
    word("No").then_some((false, marked))
}

/// The line after its box and marker: what is left, and whether a marker was there.
fn marked(line: &str) -> (&str, bool) {
    let boxed = line.trim_start_matches(['│', '|']).trim_start();
    let rest = boxed.trim_start_matches(['❯', '›', '>', '▶']);
    (rest.trim_start(), rest.len() != boxed.len())
}

/// The line's option number, if it has one: `2. Yes` loses its `2. `.
fn numbered(rest: &str) -> &str {
    match rest.split_once('.') {
        // Tellurion's `[1-9]\.\s+`: no zero, and a space after the dot.
        Some((number, after))
            if number.starts_with(|c: char| ('1'..='9').contains(&c))
                && number.chars().all(|c| c.is_ascii_digit())
                && after.starts_with(' ') =>
        {
            after.trim_start()
        }
        _ => rest,
    }
}

/// The line is a numbered "No" and nothing else, as both agents end their options.
fn numbered_no(line: &str) -> bool {
    let (rest, _) = marked(line);
    let numbered = numbered(rest);
    numbered.len() != rest.len() && numbered.trim() == "No"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prompt_is_read_from_the_screens_foot() {
        let claude = " Do you want to proceed?\n ❯ 1. Yes\n   2. Yes, and don't ask again\n   \
                      3. No, and tell Claude what to do differently (esc)\n";
        assert_eq!(
            offered(claude),
            Some(Offered {
                allow: true,
                deny: true
            })
        );
        let boxed = "│ ❯ 1. Yes\n│   2. No\n│ Esc to cancel\n";
        assert_eq!(
            offered(boxed),
            Some(Offered {
                allow: true,
                deny: true
            })
        );
        // `>` marks the selection too.
        let codex = "› Yes, proceed\n  No, and tell Codex what to do differently\n";
        assert_eq!(
            offered(codex),
            Some(Offered {
                allow: true,
                deny: true
            })
        );
        let pointed = "> 1. Yes\n  2. No, and tell Claude what to do differently (esc)\n";
        assert_eq!(
            offered(pointed),
            Some(Offered {
                allow: true,
                deny: true
            })
        );
    }

    #[test]
    fn ordinary_output_is_no_prompt() {
        assert_eq!(offered(""), None);
        assert_eq!(offered("$ ls\nREADME.md\nsrc\n"), None);
        assert_eq!(offered("Do you want to proceed?\n❯ 1. Yes\n"), None);
        // The words alone, in prose, are no prompt.
        assert_eq!(
            offered("- Yes, the build passes\n- No\nRun the suite; Esc to cancel a run.\n"),
            None
        );
        assert_eq!(
            offered(
                "❯ Yes, that is the plan the user typed earlier\nNo, and tell the user what to do differently\n"
            ),
            None
        );
        // The marker on "No" leaves Enter meaning nothing here.
        assert_eq!(offered(" ❯ 1. No\n   2. Yes\n Esc to cancel\n"), None);
        // A numbered "No" needs "Esc to cancel" beside it.
        assert_eq!(offered("│ 2. No\n│ Try another folder\n"), None);
    }

    #[test]
    fn a_prompt_that_is_not_readable_still_stands_on_screen() {
        // The marker on "No" leaves `offered` nothing to answer, but the prompt itself is there.
        let unreadable = " ❯ 1. No\n   2. Yes\n Esc to cancel\n";
        assert_eq!(offered(unreadable), None);
        assert!(waiting_on(unreadable), "a prompt stands");
        assert!(!waiting_on("$ ls\nREADME.md\n"), "a shell is no prompt");
        assert!(
            !waiting_on("Run the suite; Esc to cancel a run.\n"),
            "prose alone is no prompt"
        );
    }

    fn record(state: State, kind: Option<Kind>) -> Record {
        Record {
            state,
            kind,
            progress: None,
            app: None,
            title: None,
            msg: None,
            pgrp: None,
        }
    }

    #[test]
    fn only_a_named_permission_or_a_herdr_agent_waits_on_one() {
        let mut mine = Records::default();
        mine.report(
            String::new(),
            record(State::Blocked, Some(Kind::Permission)),
        );
        assert!(blocked(&mine).is_some(), "a program's own permission");
        let mut herdr = Records::default();
        herdr.report("herdr:p1".into(), record(State::Blocked, None));
        assert!(blocked(&herdr).is_some(), "herdr names no kind");
        let mut other = Records::default();
        other.report("build".into(), record(State::Blocked, None));
        assert!(blocked(&other).is_none(), "a block no one named");
        let mut question = Records::default();
        question.report(String::new(), record(State::Blocked, Some(Kind::Question)));
        assert!(blocked(&question).is_none(), "a question is no permission");
    }

    #[test]
    fn a_reproduction_of_a_prompt_reads_as_one() {
        // Tellurion's heuristic, kept: text that reproduces the dialog word for word reads as one. Only a producer can close this, since a screen cannot tell it from the real thing.
        let echoed =
            "> Yes, I agree\nThe prompt reads:\nNo, and tell Claude what to do differently\n";
        assert_eq!(
            offered(echoed),
            Some(Offered {
                allow: true,
                deny: true
            })
        );
    }
}
