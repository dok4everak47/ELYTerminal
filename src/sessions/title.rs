//! A session's shown title, and how long its state has lasted.

use std::time::Duration;

/// `title` without the activity glyphs an agent prefixes it with, as GhosttyEXTREME cleans a header's.
pub fn clean_title(title: &str) -> String {
    let kept = title.trim_start_matches(|c: char| !(c.is_alphanumeric() || c == '~' || c == '/'));
    kept.trim().to_string()
}

/// The title a session shows: the user's, else the program's, else the app's name.
pub fn displayed<'a>(custom: Option<&'a str>, program: &'a str, app: &'a str) -> &'a str {
    match custom {
        Some(custom) if !custom.is_empty() => custom,
        _ if program.is_empty() => app,
        _ => program,
    }
}

/// `elapsed` as a row says it: `59s`, `59m`, `1h 5m`, as GhosttyEXTREME's detail line does.
pub fn elapsed(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    if seconds < 60 {
        format!("{}s", seconds.max(1))
    } else if seconds < 3600 {
        format!("{}m", seconds / 60)
    } else {
        format!("{}h {}m", seconds / 3600, seconds % 3600 / 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_drops_the_glyphs_an_agent_leads_with() {
        assert_eq!(clean_title("✳ Claude Code"), "Claude Code");
        assert_eq!(clean_title("⠂ Update the row"), "Update the row");
        assert_eq!(clean_title("✳⠂ Two glyphs"), "Two glyphs");
        assert_eq!(clean_title("2 files changed"), "2 files changed");
        assert_eq!(clean_title("~/project"), "~/project");
        assert_eq!(clean_title("  spaced  "), "spaced");
        assert_eq!(
            clean_title("✳"),
            "",
            "a title of glyphs alone names nothing"
        );
        assert_eq!(clean_title(""), "");
    }

    #[test]
    fn a_name_the_user_gave_wins_over_the_program_s() {
        assert_eq!(displayed(Some("Deploy"), "zsh", "ELYTerminal"), "Deploy");
        assert_eq!(displayed(None, "zsh", "ELYTerminal"), "zsh");
        assert_eq!(displayed(None, "", "ELYTerminal"), "ELYTerminal");
        assert_eq!(
            displayed(Some(""), "zsh", "ELYTerminal"),
            "zsh",
            "an empty name gives way"
        );
    }

    #[test]
    fn a_state_s_time_reads_as_the_source_reads_it() {
        let said = |seconds| elapsed(Duration::from_secs(seconds));
        assert_eq!(said(0), "1s", "a moment still says a second");
        assert_eq!(said(59), "59s");
        assert_eq!(said(60), "1m");
        assert_eq!(said(3599), "59m");
        assert_eq!(said(3600), "1h 0m");
        assert_eq!(said(3900), "1h 5m");
        assert_eq!(said(86_400), "24h 0m");
    }
}
