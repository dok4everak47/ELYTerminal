use super::*;

/// The image id the cell's foreground names: a terminal reads `38;2;r;g;b` as `r<<16|g<<8|b`.
fn id_of(red: u8, green: u8, blue: u8) -> u32 {
    (u32::from(red) << 16) | (u32::from(green) << 8) | u32::from(blue)
}

#[test]
fn digits_read_from_their_diacritics() {
    // Kitty's spec: U+0305 is 0, U+030D is 1, U+030E is 2.
    assert_eq!(digit('\u{0305}'), Some(0));
    assert_eq!(digit('\u{030D}'), Some(1));
    assert_eq!(digit('\u{030E}'), Some(2));
    assert_eq!(digit('a'), None);
}

#[test]
fn yazi_placeholder_reads_as_id_row_column() {
    // yazi's own stream: `\x1b[38;2;0;84;214m` names id 21718, the APC carried `i=21718`.
    let id = id_of(0, 84, 214);
    assert_eq!(id, 21718);
    // (row 0, column 0): U+0305 U+0305 as the zero-width marks over the cell.
    let marks = ['\u{0305}', '\u{0305}'];
    assert_eq!(read(&marks, id), Some((21718, (0, 0))));
    // (row 0, column 1): U+0305 U+030D.
    let marks = ['\u{0305}', '\u{030D}'];
    assert_eq!(read(&marks, id), Some((21718, (0, 1))));
}

#[test]
fn a_high_byte_extends_the_id() {
    // Kitty's spec: 42 + (2 << 24) reads with U+030E as the third mark.
    let marks = ['\u{0305}', '\u{0305}', '\u{030E}'];
    assert_eq!(read(&marks, 42), Some((42 + (2 << 24), (0, 0))));
    // A third mark that names no digit reads as nothing.
    let marks = ['\u{0305}', '\u{0305}', 'x'];
    assert_eq!(read(&marks, 42), None);
}

#[test]
fn other_cells_are_not_placeholders() {
    assert_eq!(read(&['\u{0305}'], 1), None, "one mark is no place");
    assert_eq!(read(&['a', '\u{0305}'], 1), None);
    assert_eq!(read(&[], 1), None);
}
