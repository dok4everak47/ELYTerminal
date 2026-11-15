mod store;
#[cfg(test)]
mod tests;
pub mod window;

use std::{
    env,
    ffi::OsStr,
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::{sessions::Accent, themes};

pub use store::{SettingsStore, load, save};

/// Where a new session starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartIn {
    #[default]
    Home,
    Session,
    Closed,
    /// The folder the app last quit in, which the settings keep.
    Last,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorStyle {
    #[default]
    Block,
    Bar,
    Underline,
    Hollow,
}

/// Which Option keys type Alt on macOS.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionAsAlt {
    #[default]
    Off,
    Left,
    Right,
    Both,
}

/// What a program's OSC 52 write does: replace the clipboard, or ask first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardWrite {
    #[default]
    Allow,
    Ask,
}

/// What selecting text copies, and where: this system's own selection, the clipboard, or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyOnSelect {
    #[default]
    None,
    Selection,
    Clipboard,
    Both,
}

impl CopyOnSelect {
    /// Whether a selection goes to the selection this system keeps, Linux's primary.
    pub fn selection(self) -> bool {
        matches!(self, CopyOnSelect::Selection | CopyOnSelect::Both)
    }

    /// Whether it goes to the clipboard.
    pub fn clipboard(self) -> bool {
        matches!(self, CopyOnSelect::Clipboard | CopyOnSelect::Both)
    }
}

impl<'de> Deserialize<'de> for CopyOnSelect {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // A settings file from before this choice held a yes or a no.
        struct Written;
        impl serde::de::Visitor<'_> for Written {
            type Value = CopyOnSelect;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("none, selection, clipboard, both, or true or false")
            }

            fn visit_bool<E: serde::de::Error>(self, on: bool) -> Result<CopyOnSelect, E> {
                Ok(if on {
                    CopyOnSelect::Both
                } else {
                    CopyOnSelect::None
                })
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<CopyOnSelect, E> {
                match value {
                    "none" => Ok(CopyOnSelect::None),
                    "selection" => Ok(CopyOnSelect::Selection),
                    "clipboard" => Ok(CopyOnSelect::Clipboard),
                    "both" => Ok(CopyOnSelect::Both),
                    other => Err(E::unknown_variant(
                        other,
                        &["none", "selection", "clipboard", "both"],
                    )),
                }
            }
        }
        deserializer.deserialize_any(Written)
    }
}

/// What the middle button does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MiddleClick {
    /// Pastes what is selected, as Linux's X11 does.
    #[default]
    Selection,
    /// Pastes the clipboard.
    Clipboard,
    Nothing,
}

/// What the right panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelTab {
    #[default]
    Git,
    Files,
    Blocks,
    Ports,
    Review,
    Memory,
    Environment,
}

impl PanelTab {
    /// The segment's id, as the settings and the panel switch name it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Git => "git",
            Self::Files => "files",
            Self::Blocks => "blocks",
            Self::Ports => "ports",
            Self::Review => "review",
            Self::Memory => "memory",
            Self::Environment => "environment",
        }
    }
}

/// What Restore puts back: no image, shown whole, lightly veiled.
pub const IMAGE_DEFAULTS: BackgroundImage = BackgroundImage {
    image: String::new(),
    opacity: 1.0,
    veil: 0.35,
};

/// The window's background image: its path, how strongly it shows, and how strongly a veil covers it.
pub struct BackgroundImage {
    /// Empty shows none.
    pub image: String,
    pub opacity: f32,
    pub veil: f32,
}

/// A session the app was left with: its folder, the name and colour its user gave it, and whether it was pinned.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeptSession {
    /// The folder it stood in; empty names none.
    pub folder: String,
    /// The name the user gave it, when they gave one.
    pub title: Option<String>,
    /// The colour its row wore.
    pub accent: Option<Accent>,
    pub pinned: bool,
}

/// Everything the settings window edits. A field the file leaves out takes its default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// A program path; empty runs the login shell.
    pub shell: String,
    /// A program that opens a session's folder; empty hides the row's editor button.
    pub editor: String,
    pub start_in: StartIn,
    /// The folder the shown session stood in when the app last quit; empty names none.
    pub last_folder: String,
    /// The sessions open when the app last ran, in their order, which the next start opens again.
    pub sessions: Vec<KeptSession>,
    /// The place of the session shown when the app last ran, from 0.
    pub active_session: usize,
    pub theme: String,
    /// The theme while the system is dark; none keeps `theme`.
    pub dark_theme: Option<String>,
    pub font_family: String,
    /// Families tried in order for a character Font family lacks.
    pub font_fallbacks: Vec<String>,
    pub font_size: f32,
    pub line_height: f32,
    pub ligatures: bool,
    pub cursor_style: CursorStyle,
    pub cursor_blink: bool,
    pub background_opacity: f32,
    pub background_blur: bool,
    /// A full path to the terminal's background image; empty shows none.
    pub background_image: String,
    /// How strongly the background image shows, from 0 to 1.
    pub background_image_opacity: f32,
    /// How strongly the veil darkens the image under the columns' text, from 0 to 1.
    pub background_image_veil: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub scrollback: u32,
    pub option_as_alt: OptionAsAlt,
    pub copy_on_select: CopyOnSelect,
    /// What a program's OSC 52 write does.
    pub clipboard_write: ClipboardWrite,
    pub middle_click: MiddleClick,
    /// A program may resize the window to the grid it names, by `CSI 8 ; rows ; cols t`.
    pub window_resize: bool,
    /// Ely peeks over the main window's top edge.
    pub ely: bool,
    /// Who peeks while `ely` is on.
    pub pet: Pet,
    /// A check for a newer release at start and once a day.
    pub check_updates: bool,
    pub show_sessions: bool,
    pub show_panel: bool,
    /// The sessions column draws one line a session.
    pub sessions_condensed: bool,
    pub panel: PanelTab,
    /// The sessions and right columns' widths, in pixels, as their borders were dragged.
    pub sessions_width: f32,
    pub panel_width: f32,
    /// The main window's size, unmaximized, in pixels.
    pub window_width: f32,
    pub window_height: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            shell: String::new(),
            editor: String::new(),
            start_in: StartIn::Home,
            last_folder: String::new(),
            sessions: Vec::new(),
            active_session: 0,
            theme: themes::default_id().into(),
            dark_theme: None,
            font_family: "JetBrains Mono".into(),
            font_fallbacks: Vec::new(),
            font_size: 13.0,
            line_height: 1.2,
            ligatures: true,
            cursor_style: CursorStyle::Block,
            cursor_blink: true,
            background_opacity: 0.88,
            background_blur: true,
            background_image: IMAGE_DEFAULTS.image,
            background_image_opacity: IMAGE_DEFAULTS.opacity,
            background_image_veil: IMAGE_DEFAULTS.veil,
            padding_x: 10.0,
            padding_y: 8.0,
            scrollback: 10_000,
            option_as_alt: OptionAsAlt::Off,
            copy_on_select: CopyOnSelect::None,
            clipboard_write: ClipboardWrite::Allow,
            middle_click: MiddleClick::Selection,
            ely: true,
            pet: Pet::Ely,
            check_updates: true,
            show_sessions: true,
            window_resize: false,
            show_panel: true,
            sessions_condensed: false,
            panel: PanelTab::Git,
            sessions_width: SESSIONS_LEAST,
            panel_width: PANEL_LEAST,
            window_width: 1200.0,
            window_height: 760.0,
        }
    }
}

pub const FONT_SIZE: RangeInclusive<f32> = 6.0..=72.0;
pub const LINE_HEIGHT: RangeInclusive<f32> = 1.0..=2.0;
pub const OPACITY: RangeInclusive<f32> = 0.3..=1.0;
pub const IMAGE_OPACITY: RangeInclusive<f32> = 0.0..=1.0;
pub const PADDING: RangeInclusive<f32> = 0.0..=64.0;
pub const SCROLLBACK: RangeInclusive<u32> = 0..=100_000;
pub const COLUMN: RangeInclusive<f32> = 160.0..=960.0;
/// The width each side column opens at, which is also the least it may be dragged to: under it, it crowds what it names.
pub const SESSIONS_LEAST: f32 = 260.0;
pub const PANEL_LEAST: f32 = 240.0;
pub const WINDOW: RangeInclusive<f32> = 100.0..=16384.0;

/// Who peeks over the main window's edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pet {
    /// Ely, the icon's girl.
    #[default]
    Ely,
    /// The nai, the round yellow critter.
    Nai,
}

impl Settings {
    /// The folder a session starts in while Start in asks for the kept one: it, while it is still a folder, else `home`.
    pub fn kept_folder(&self, home: &Path) -> PathBuf {
        if self.start_in != StartIn::Last || self.last_folder.is_empty() {
            return home.to_path_buf();
        }
        let kept = Path::new(&self.last_folder);
        if kept.is_dir() {
            return kept.to_path_buf();
        }
        log::warn!(
            "settings: the kept folder {} is no folder, so home stands in",
            self.last_folder
        );
        home.to_path_buf()
    }

    /// Every value inside its range, every theme built in; the error names the field.
    pub fn validate(&self) -> anyhow::Result<()> {
        within("font_size", self.font_size, &FONT_SIZE)?;
        within("line_height", self.line_height, &LINE_HEIGHT)?;
        within("background_opacity", self.background_opacity, &OPACITY)?;
        within(
            "background_image_opacity",
            self.background_image_opacity,
            &IMAGE_OPACITY,
        )?;
        within(
            "background_image_veil",
            self.background_image_veil,
            &IMAGE_OPACITY,
        )?;
        within("padding_x", self.padding_x, &PADDING)?;
        within("padding_y", self.padding_y, &PADDING)?;
        within("scrollback", self.scrollback, &SCROLLBACK)?;
        within("sessions_width", self.sessions_width, &COLUMN)?;
        within("panel_width", self.panel_width, &COLUMN)?;
        within("window_width", self.window_width, &WINDOW)?;
        within("window_height", self.window_height, &WINDOW)?;
        anyhow::ensure!(
            !self
                .sessions
                .iter()
                .any(|session| session.folder.is_empty()),
            "sessions holds a session with no folder"
        );
        anyhow::ensure!(
            self.active_session < self.sessions.len().max(1),
            "active_session is {}, but {} sessions are kept",
            self.active_session,
            self.sessions.len()
        );
        for (field, id) in [
            ("theme", Some(&self.theme)),
            ("dark_theme", self.dark_theme.as_ref()),
        ] {
            if let Some(id) = id {
                anyhow::ensure!(themes::known(id), "{field} is {id:?}, no built-in theme");
            }
        }
        anyhow::ensure!(!self.font_family.is_empty(), "font_family is empty");
        anyhow::ensure!(
            !self.font_fallbacks.iter().any(String::is_empty),
            "font_fallbacks holds an empty family"
        );
        for (field, program) in [("shell", &self.shell), ("editor", &self.editor)] {
            if !program.is_empty() {
                program_path(field, program)?;
            }
        }
        if !self.background_image.is_empty() {
            image_path(&self.background_image)?;
        }
        Ok(())
    }

    /// Puts the window's background image back to no image at its default opacity and veil.
    pub fn restore_background(&mut self) {
        self.background_image = IMAGE_DEFAULTS.image.clone();
        self.background_image_opacity = IMAGE_DEFAULTS.opacity;
        self.background_image_veil = IMAGE_DEFAULTS.veil;
    }

    /// Whether the background image already stands where `restore_background` leaves it.
    pub fn background_is_default(&self) -> bool {
        self.background_image.is_empty()
            && self.background_image_opacity == IMAGE_DEFAULTS.opacity
            && self.background_image_veil == IMAGE_DEFAULTS.veil
    }
}

/// The image at `image`: a file at a full path this user may read.
fn image_path(image: &str) -> anyhow::Result<()> {
    let path = Path::new(image);
    anyhow::ensure!(
        path.is_absolute(),
        "background_image is {image:?}, which is not a full path"
    );
    anyhow::ensure!(
        path.is_file(),
        "background_image is {image:?}, which names no file"
    );
    std::fs::File::open(path)
        .with_context(|| format!("background_image is {image:?}, which cannot be read"))?;
    Ok(())
}

/// The program `field` names, as a session starts it or a row opens it: a file at a full path, or the first in `PATH`'s full folders.
pub fn program_path(field: &str, program: &str) -> anyhow::Result<String> {
    let folders = env::var_os("PATH").unwrap_or_default();
    find(field, program, &folders)
}

/// `program`'s file, or the first one named so in `folders`, listed as `PATH` lists them.
fn find(field: &str, program: &str, folders: &OsStr) -> anyhow::Result<String> {
    let path = Path::new(program);
    // A relative path, or a relative folder, would hang on each session's own folder.
    let found = if path.is_absolute() {
        runnable(path).then(|| path.to_path_buf())
    } else if path.components().count() == 1 {
        env::split_paths(folders)
            .filter(|folder| folder.is_absolute())
            .map(|folder| folder.join(program))
            .find(|file| runnable(file))
    } else {
        None
    };
    let found = found.with_context(|| format!("{field} is {program:?}, which names no program"))?;
    let text = found.to_str().with_context(|| {
        format!(
            "{field} is {program:?}, found at {}, which is not UTF-8",
            found.display()
        )
    })?;
    Ok(text.to_string())
}

/// Whether `path` is a file the running user may run, as the system answers, ACLs too.
fn runnable(path: &Path) -> bool {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let Ok(name) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    path.is_file() && unsafe { libc::access(name.as_ptr(), libc::X_OK) } == 0
}

fn within<T: PartialOrd + std::fmt::Display>(
    field: &str,
    value: T,
    range: &RangeInclusive<T>,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        range.contains(&value),
        "{field} is {value}, outside {} to {}",
        range.start(),
        range.end()
    );
    Ok(())
}
