//! The terminal's face and the interface's scale, as the settings keep them.

use crate::settings::*;

#[test]
fn the_font_and_scroll_fields_load_and_check() {
    let settings: Settings = serde_json::from_str(
        r#"{"font_weight": 500.0, "font_weight_bold": 800.0, "cell_width": 1.1,
            "minimum_contrast": 4.5, "scroll_speed": 2.0, "ui_scale": 1.25}"#,
    )
    .expect("a file");
    assert_eq!(settings.font_weight, 500.0);
    assert_eq!(settings.font_weight_bold, 800.0);
    assert_eq!(settings.cell_width, 1.1);
    assert_eq!(settings.minimum_contrast, 4.5);
    assert_eq!(settings.scroll_speed, 2.0);
    assert_eq!(settings.ui_scale, 1.25);
    settings.validate().expect("each inside its range");
}

#[test]
fn a_weight_or_scale_out_of_range_names_its_field() {
    let settings = Settings {
        font_weight: 50.0,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("50 is too light");
    assert_eq!(error.to_string(), "font_weight is 50, outside 100 to 900");
    let settings = Settings {
        ui_scale: 2.0,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("2 is too large");
    assert_eq!(error.to_string(), "ui_scale is 2, outside 0.8 to 1.5");
    let settings = Settings {
        minimum_contrast: 0.5,
        ..Settings::default()
    };
    let error = settings
        .validate()
        .expect_err("0.5 asks for less than none");
    assert_eq!(
        error.to_string(),
        "minimum_contrast is 0.5, outside 1 to 21"
    );
}
