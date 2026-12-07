//! The window's background image, and its opacity and veil.

use std::env;

use crate::settings::*;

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
    let folder = env::temp_dir().join(format!("terminai-image-{}", std::process::id()));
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
fn restoring_the_background_image_takes_all_three_fields_back() {
    use std::fs;

    let folder = env::temp_dir().join(format!("terminai-restore-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a test folder");
    let file = folder.join("wall.png");
    fs::write(&file, b"png").expect("a test image");
    let named = file.to_str().expect("a UTF-8 temp path");
    let fresh = Settings::default();
    let moved = Settings {
        background_image: named.into(),
        background_image_opacity: 0.4,
        background_image_veil: 0.9,
        ..Settings::default()
    };
    assert!(fresh.background_is_default(), "a new settings stands there");
    assert!(!moved.background_is_default(), "a picture has been set");
    let mut restored = moved;
    restored.restore_background();
    assert!(restored.background_is_default(), "restore lands");
    assert_eq!(restored.background_image, IMAGE_DEFAULTS.image);
    assert_eq!(restored.background_image_opacity, IMAGE_DEFAULTS.opacity);
    assert_eq!(restored.background_image_veil, IMAGE_DEFAULTS.veil);
    // A new settings is what restore yields, so the two cannot drift apart.
    let from_default = (
        Settings::default().background_image_opacity,
        Settings::default().background_image_veil,
    );
    assert_eq!(
        (
            restored.background_image_opacity,
            restored.background_image_veil
        ),
        from_default,
        "the same numbers a new settings uses"
    );
    // Restoring again changes nothing.
    let mut again = restored.clone();
    again.restore_background();
    assert_eq!(again, restored, "restore twice is restore once");
    restored.validate().expect("the restore validates");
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
fn a_veil_outside_its_range_names_its_field() {
    let settings = Settings {
        background_image_veil: -0.1,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("too clear");
    assert_eq!(
        error.to_string(),
        "background_image_veil is -0.1, outside 0 to 1"
    );
}
