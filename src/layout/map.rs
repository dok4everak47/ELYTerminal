//! The map's parts and their visibility, pure logic for the window.

/// A part of the terminal window the map shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Sessions,
    Terminal,
    Panel,
}

impl Part {
    /// The box's label.
    pub fn title(self) -> &'static str {
        match self {
            Self::Sessions => "Sessions",
            Self::Terminal => "Terminal",
            Self::Panel => "Right panel",
        }
    }

    /// What the part holds, for the map's small print.
    pub fn detail(self) -> &'static str {
        match self {
            Self::Sessions => "The sessions, their groups and agents",
            Self::Panel => "Git, Files, Blocks, Ports, Review, Memory, Environment",
            Self::Terminal => "Your shells, always the centre",
        }
    }
}

/// The parts in their drawn order, each with whether it shows.
pub fn parts(show_sessions: bool, show_panel: bool) -> Vec<(Part, bool)> {
    vec![
        (Part::Sessions, show_sessions),
        (Part::Terminal, true),
        (Part::Panel, show_panel),
    ]
}

/// The standard layout: both side parts show.
pub fn standard() -> (bool, bool) {
    (true, true)
}
