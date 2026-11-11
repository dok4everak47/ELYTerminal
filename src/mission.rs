//! Mission Control: every session as a card, the ones that need you first.

use std::path::Path;

use crate::sessions::orb::Look;

#[cfg(test)]
mod tests;
pub(crate) mod view;

/// One session as the overview shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Its place in the workspace, for the card's own words.
    pub place: usize,
    /// The process that runs it, which a press follows: an index would follow a session that closed.
    pub pid: usize,
    pub title: String,
    /// The folder's last part, empty while it names none.
    pub folder: String,
    /// What it shows: the same mark its row wears, or none while it reports nothing.
    pub look: Option<Look>,
    /// The progress a working program reports, from 0 to 100.
    pub progress: Option<u8>,
    /// What the record it shows calls its task, else its app.
    pub doing: String,
    /// How long the workspace has known it ended unseen, where it has.
    pub held: Option<u64>,
}

impl Card {
    /// The order cards stand in: what waits on you, then what works, then what ended, then the rest.
    pub fn rank(&self) -> u8 {
        match self.look {
            Some(Look::Waiting) => 0,
            Some(Look::Working(_)) => 1,
            Some(Look::Error) => 2,
            Some(Look::Done) => 3,
            Some(Look::Idle) => 4,
            None => 5,
        }
    }

    /// The word a card wears for what it shows.
    pub fn state_word(&self) -> &'static str {
        match self.look {
            Some(Look::Waiting) => "Needs you",
            Some(Look::Working(_)) => "Working",
            Some(Look::Error) => "Error",
            Some(Look::Done) => "Done",
            Some(Look::Idle) => "Idle",
            None => "No report",
        }
    }

    /// The folder's last part, which a card shows under its title.
    pub fn folder_name(folder: &Path) -> String {
        folder
            .file_name()
            .map(|part| part.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// Sorts the cards the way the overview draws them, its own order kept within one rank.
pub fn ordered(cards: &[Card]) -> Vec<Card> {
    let mut out = cards.to_vec();
    out.sort_by_key(|card| (card.rank(), card.place));
    out
}

/// How long ago `seconds` was, in the unit a card shows.
pub fn ago(seconds: u64) -> String {
    match seconds {
        0..=59 => format!("{seconds}s"),
        60..=3599 => format!("{}m", seconds / 60),
        3600..=86_399 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86_400),
    }
}
