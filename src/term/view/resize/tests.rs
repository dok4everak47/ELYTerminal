//! Which window sizes the display's grid owns.

use super::on_grid;

#[test]
fn a_full_or_half_or_third_tile_sits_on_the_grid() {
    assert!(on_grid(0.0, 1920.0, 0.0, 1920.0));
    assert!(on_grid(0.0, 960.0, 0.0, 1920.0));
    assert!(on_grid(960.0, 960.0, 0.0, 1920.0));
    assert!(on_grid(640.0, 640.0, 0.0, 1920.0));
    assert!(on_grid(0.0, 1280.0, 0.0, 1920.0), "two thirds");
    assert!(on_grid(0.0, 480.0, 0.0, 1920.0), "a quarter width");
}

#[test]
fn a_window_off_the_grid_or_of_another_size_is_free() {
    assert!(
        !on_grid(120.0, 960.0, 0.0, 1920.0),
        "a half width moved off the grid"
    );
    assert!(
        !on_grid(0.0, 700.0, 0.0, 1920.0),
        "seven twelfths is no tile"
    );
}
