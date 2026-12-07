//! Which session the next-waiting key shows.

use super::next;

#[test]
fn the_next_waiting_session_wraps() {
    assert_eq!(next(2, &[true, false, false]), Some(0));
    assert_eq!(next(0, &[false, true, false]), Some(1));
    assert_eq!(next(1, &[false, true, true]), Some(2));
}

#[test]
fn nothing_waits_so_nothing_moves() {
    assert_eq!(next(0, &[false, false]), None);
    assert_eq!(next(0, &[]), None);
}
