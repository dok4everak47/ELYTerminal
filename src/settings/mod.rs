mod store;
pub mod window;

use std::{env, ffi::OsStr, ops::RangeInclusive, path::Path};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::themes;

pub use store::{SettingsStore, load, save};

/// Where a new session starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartIn {
    #[default]
    Home,
    Session,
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

/// What the right panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelTab {
    #[default]
    Git,
    Files,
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
    pub theme: String,
    /// The theme while the system is dark; none keeps `theme`.
    pub dark_theme: Option<String>,
    pub font_family: String,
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
    pub padding_x: f32,
    pub padding_y: f32,
    pub scrollback: u32,
    pub option_as_alt: OptionAsAlt,
    pub copy_on_select: bool,
    /// Ely peeks over the main window's top edge.
    pub ely: bool,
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
            theme: themes::default_id().into(),
            dark_theme: None,
            font_family: "JetBrains Mono".into(),
            font_size: 13.0,
            line_height: 1.2,
            ligatures: true,
            cursor_style: CursorStyle::Block,
            cursor_blink: true,
            background_opacity: 0.88,
            background_blur: true,
            background_image: String::new(),
            background_image_opacity: 1.0,
            padding_x: 10.0,
            padding_y: 8.0,
            scrollback: 10_000,
            option_as_alt: OptionAsAlt::Off,
            copy_on_select: false,
            ely: true,
            show_sessions: true,
            show_panel: true,
            sessions_condensed: false,
            panel: PanelTab::Git,
            sessions_width: 240.0,
            panel_width: 240.0,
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
pub const WINDOW: RangeInclusive<f32> = 100.0..=16384.0;

impl Settings {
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
        within("padding_x", self.padding_x, &PADDING)?;
        within("padding_y", self.padding_y, &PADDING)?;
        within("scrollback", self.scrollback, &SCROLLBACK)?;
        within("sessions_width", self.sessions_width, &COLUMN)?;
        within("panel_width", self.panel_width, &COLUMN)?;
        within("window_width", self.window_width, &WINDOW)?;
        within("window_height", self.window_height, &WINDOW)?;
        for (field, id) in [
            ("theme", Some(&self.theme)),
            ("dark_theme", self.dark_theme.as_ref()),
        ] {
            if let Some(id) = id {
                anyhow::ensure!(themes::known(id), "{field} is {id:?}, no built-in theme");
            }
        }
        anyhow::ensure!(!self.font_family.is_empty(), "font_family is empty");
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

    /// The alpha a program's ground paints at: whole over the image, else the window's.
    pub fn ground_alpha(&self) -> f32 {
        if self.background_image.is_empty() || self.background_image_opacity <= 0.0 {
            self.background_opacity
        } else {
            1.0
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        Settings::default().validate().expect("defaults pass");
    }

    #[test]
    fn a_value_out_of_range_names_its_field() {
        let settings = Settings {
            line_height: 2.5,
            ..Settings::default()
        };
        let error = settings.validate().expect_err("2.5 is too tall");
        assert_eq!(error.to_string(), "line_height is 2.5, outside 1 to 2");
        let settings = Settings {
            scrollback: 100_001,
            ..Settings::default()
        };
        let error = settings.validate().expect_err("too many lines");
        assert_eq!(
            error.to_string(),
            "scrollback is 100001, outside 0 to 100000"
        );
        let settings = Settings {
            window_width: 50.0,
            ..Settings::default()
        };
        let error = settings.validate().expect_err("too narrow");
        assert_eq!(
            error.to_string(),
            "window_width is 50, outside 100 to 16384"
        );
        let settings = Settings {
            panel_width: 1000.0,
            ..Settings::default()
        };
        let error = settings.validate().expect_err("too wide");
        assert_eq!(error.to_string(), "panel_width is 1000, outside 160 to 960");
    }

    #[test]
    fn a_shell_names_a_program_or_none() {
        let shell = |shell: &str| Settings {
            shell: shell.into(),
            ..Settings::default()
        };
        assert!(shell("").validate().is_ok(), "the login shell");
        assert!(shell("sh").validate().is_ok(), "a name on PATH");
        let error = shell("/no/such/shell").validate().expect_err("no file");
        let said = "shell is \"/no/such/shell\", which names no program";
        assert_eq!(error.to_string(), said);
        assert!(shell("bin/sh").validate().is_err(), "a relative path");
        {
            let sh = find("shell", "sh", OsStr::new("/bin")).expect("sh");
            assert_eq!(sh, "/bin/sh");
            let root = OsStr::new("/");
            assert!(
                find("shell", "bin/sh", root).is_err(),
                "a relative path, though / holds bin/sh"
            );
            assert!(shell("/bin/sh").validate().is_ok());
            assert!(shell("/bin").validate().is_err(), "a folder");
            assert!(
                shell("/etc/hosts").validate().is_err(),
                "a file that does not run"
            );
        }
    }

    #[test]
    fn an_editor_names_a_program_or_none() {
        let editor = |editor: &str| Settings {
            editor: editor.into(),
            ..Settings::default()
        };
        assert!(editor("").validate().is_ok(), "no editor");
        assert!(editor("/bin/sh").validate().is_ok());
        let error = editor("/no/such/editor").validate().expect_err("no file");
        assert_eq!(
            error.to_string(),
            "editor is \"/no/such/editor\", which names no program"
        );
    }

    #[test]
    fn a_shell_runs_for_this_user_from_a_full_folder() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let folder = std::env::temp_dir().join(format!("elyterminal-shell-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a test folder");
        let file = folder.join("review-shell");
        fs::write(&file, "#!/bin/sh\n").expect("a script");
        // Root may run what any execute bit allows.
        let root = unsafe { libc::geteuid() } == 0;
        for (mode, runs) in [(0o644, false), (0o641, root), (0o755, true)] {
            fs::set_permissions(&file, fs::Permissions::from_mode(mode)).expect("a mode");
            assert_eq!(runnable(&file), runs, "mode {mode:o}");
        }
        let found = find("shell", "review-shell", folder.as_os_str()).expect("a program");
        assert_eq!(Path::new(&found), file);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_at_a_path_not_in_utf_8_counts_for_none() {
        use std::{
            ffi::OsString,
            fs,
            os::unix::{ffi::OsStringExt, fs::PermissionsExt},
            path::PathBuf,
        };
        let folder = env::temp_dir().join(format!("elyterminal-bytes-{}-", std::process::id()));
        let mut name = folder.into_os_string().into_vec();
        name.push(0xff);
        let folder = PathBuf::from(OsString::from_vec(name));
        fs::create_dir_all(&folder).expect("a folder named in raw bytes");
        let file = folder.join("review-shell");
        fs::write(&file, "#!/bin/sh\n").expect("a script");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("755");
        assert!(runnable(&file), "the file runs");
        let error = find("shell", "review-shell", folder.as_os_str()).expect_err("not UTF-8");
        assert!(error.to_string().ends_with("which is not UTF-8"), "{error}");
        fs::remove_dir_all(&folder).expect("cleanup");
    }

    #[test]
    fn a_relative_folder_counts_for_none() {
        // Tests run in the crate, whose scripts folder holds a program.
        let scripts = OsStr::new("scripts");
        assert!(runnable(Path::new("scripts/check.sh")));
        assert!(find("shell", "check.sh", scripts).is_err());
    }

    #[test]
    fn a_nan_is_out_of_range() {
        let settings = Settings {
            font_size: f32::NAN,
            ..Settings::default()
        };
        assert!(settings.validate().is_err());
    }

    #[test]
    fn a_background_image_names_a_readable_file_or_none() {
        use std::fs::{self, Permissions};
        use std::os::unix::fs::PermissionsExt;

        let image = |image: &str| Settings {
            background_image: image.into(),
            ..Settings::default()
        };
        assert!(image("").validate().is_ok(), "no image");
        let error = image("wall.png").validate().expect_err("a relative path");
        assert_eq!(
            error.to_string(),
            "background_image is \"wall.png\", which is not a full path"
        );
        let error = image("/no/such/wall.png").validate().expect_err("no file");
        assert_eq!(
            error.to_string(),
            "background_image is \"/no/such/wall.png\", which names no file"
        );
        let folder = env::temp_dir().join(format!("elyterminal-image-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a test folder");
        let file = folder.join("wall.png");
        fs::write(&file, b"png").expect("a test image");
        let at = file.to_str().expect("a UTF-8 temp path");
        assert!(image(at).validate().is_ok(), "a file at a full path");
        assert!(
            image(folder.to_str().expect("a UTF-8 temp path"))
                .validate()
                .is_err(),
            "a folder"
        );
        // Root may read what any mode allows.
        if unsafe { libc::geteuid() } != 0 {
            fs::set_permissions(&file, Permissions::from_mode(0o000)).expect("a mode");
            let error = image(at).validate().expect_err("unreadable");
            assert!(
                error.to_string().contains("which cannot be read"),
                "{error}"
            );
        }
        fs::remove_dir_all(&folder).expect("cleanup");
    }

    #[test]
    fn an_image_opacity_outside_its_range_names_its_field() {
        let settings = Settings {
            background_image_opacity: 2.0,
            ..Settings::default()
        };
        let error = settings.validate().expect_err("too strong");
        assert_eq!(
            error.to_string(),
            "background_image_opacity is 2, outside 0 to 1"
        );
    }

    #[test]
    fn a_grounds_alpha_is_whole_over_an_image() {
        let mut settings = Settings {
            background_opacity: 0.88,
            ..Settings::default()
        };
        assert_eq!(
            settings.ground_alpha(),
            0.88,
            "no image, the window's opacity"
        );
        settings.background_image = "/wall.png".into();
        assert_eq!(
            settings.ground_alpha(),
            1.0,
            "an image, the ground is whole"
        );
        settings.background_image_opacity = 0.0;
        assert_eq!(settings.ground_alpha(), 0.88, "an image that draws nothing");
    }

    #[test]
    fn an_unknown_theme_fails() {
        let settings = Settings {
            dark_theme: Some(String::new()),
            ..Settings::default()
        };
        assert_eq!(
            settings.validate().expect_err("empty").to_string(),
            "dark_theme is \"\", no built-in theme"
        );
        let settings = Settings {
            theme: "mocha".into(),
            ..Settings::default()
        };
        assert_eq!(
            settings.validate().expect_err("unknown").to_string(),
            "theme is \"mocha\", no built-in theme"
        );
    }
}
