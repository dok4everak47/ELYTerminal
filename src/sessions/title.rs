//! A session's shown title, and how long its state has lasted.

use std::time::Duration;

use crate::term::Agent;

/// `title` without the activity glyphs an agent prefixes it with, as GhosttyEXTREME cleans a header's.
pub fn clean_title(title: &str) -> String {
    let kept = title.trim_start_matches(|c: char| !(c.is_alphanumeric() || c == '~' || c == '/'));
    kept.trim().to_string()
}

/// The title a session shows: the user's, else the agent's where the program's is the launcher's, else the program's, else the app's name.
pub fn displayed<'a>(
    custom: Option<&'a str>,
    program: &'a str,
    app: &'a str,
    agent: Option<Agent>,
) -> &'a str {
    match (custom.filter(|custom| !custom.is_empty()), agent) {
        (Some(custom), _) => custom,
        (None, Some(agent)) if fronted(program, agent) => agent.name(),
        _ if program.is_empty() => app,
        _ => program,
    }
}

/// Whether `program` is the launcher's own title, so the agent behind it should name the session: dsh-tui names itself, which hid Hermes.
fn fronted(program: &str, agent: Agent) -> bool {
    agent != Agent::DeepSeek && program.to_lowercase().contains(LAUNCHER)
}

/// The launcher's name, which its own title carries.
const LAUNCHER: &str = "deepseek";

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

/// How long until `elapsed`'s reading changes: a second, then a minute, as `elapsed` says it.
pub fn clock_wake(elapsed: Duration) -> Duration {
    let seconds = elapsed.as_secs();
    if seconds < 60 {
        let shown = seconds.max(1);
        Duration::from_millis((shown + 1) * 1000 - elapsed.as_millis() as u64)
    } else {
        Duration::from_secs(60 - seconds % 60)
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
        assert_eq!(
            displayed(Some("Deploy"), "zsh", "ELYTerminal", None),
            "Deploy"
        );
        assert_eq!(displayed(None, "zsh", "ELYTerminal", None), "zsh");
        assert_eq!(displayed(None, "", "ELYTerminal", None), "ELYTerminal");
        assert_eq!(
            displayed(Some(""), "zsh", "ELYTerminal", None),
            "zsh",
            "an empty name gives way"
        );
    }

    #[test]
    fn a_launcher_s_own_title_gives_way_to_the_agent_it_fronts() {
        // dsh-tui titles itself, so Hermes behind it names the session.
        assert_eq!(
            displayed(None, "DEEPSEEK HARNESS", "ELYTerminal", Some(Agent::Hermes)),
            "Hermes"
        );
        assert_eq!(
            displayed(None, "deepseek harness", "ELYTerminal", Some(Agent::Claude)),
            "Claude"
        );
        // The launcher with no agent behind it stays itself.
        assert_eq!(
            displayed(
                None,
                "DEEPSEEK HARNESS",
                "ELYTerminal",
                Some(Agent::DeepSeek)
            ),
            "DEEPSEEK HARNESS"
        );
        assert_eq!(
            displayed(None, "DEEPSEEK HARNESS", "ELYTerminal", None),
            "DEEPSEEK HARNESS"
        );
        // An agent's own title is its business.
        assert_eq!(
            displayed(None, "✳ Claude Code", "ELYTerminal", Some(Agent::Claude)),
            "✳ Claude Code"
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

    #[test]
    fn the_clock_wakes_at_the_next_reading_it_shows() {
        let wake = clock_wake;
        assert_eq!(
            wake(Duration::from_millis(200)),
            Duration::from_millis(1800)
        );
        assert_eq!(
            wake(Duration::from_millis(30_500)),
            Duration::from_millis(500)
        );
        assert_eq!(
            wake(Duration::from_millis(59_900)),
            Duration::from_millis(100)
        );
        assert_eq!(wake(Duration::from_secs(60)), Duration::from_secs(60));
        assert_eq!(wake(Duration::from_secs(3599)), Duration::from_secs(1));
        assert_eq!(wake(Duration::from_secs(3900)), Duration::from_secs(60));
    }
}
