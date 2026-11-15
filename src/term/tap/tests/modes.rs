use super::*;

#[test]
fn mouse_modes_follow_private_modes_in_order_across_reads() {
    use crate::term::mouse::{Format, Tracking};
    let mut modes = Scanner::default();
    assert_eq!(modes.feed(b"a\x1b[?").modes, None);
    assert!(modes.feed(b"1006;9h").modes.is_some());
    assert_eq!(modes.flags.mouse.format, Format::Sgr);
    assert_eq!(modes.flags.mouse.tracking, Tracking::X10);
    assert_eq!(modes.feed(b"\x1b[9m\x1b[?25l\x1b[?9").modes, None);
    assert!(modes.feed(b"l").modes.is_some());
    assert_eq!(modes.flags.mouse.tracking, Tracking::Off);
    modes.feed(b"\x1b[?1000h\x1b[?9h\x1b[?9l");
    assert_eq!(modes.flags.mouse.tracking, Tracking::Off, "9 replaced 1000");
    modes.feed(b"\x1b[?1002h");
    let reset = modes.feed(b"\x1bc");
    assert_eq!(reset.modes, Some(Flags::default()), "a reset ends it");
    modes.feed(b"\x1b[?09;\x1b[?1003h");
    assert_eq!(modes.flags.mouse.tracking, Tracking::Any);
}

#[test]
fn backspace_and_visibility_follow_their_modes() {
    let mut modes = Scanner::default();
    assert!(
        modes
            .feed(b"\x1b[?67h")
            .modes
            .is_some_and(|flags| flags.backarrow),
        "DECBKM set"
    );
    assert!(
        modes
            .feed(b"\x1b[?67l")
            .modes
            .is_some_and(|flags| !flags.backarrow),
        "DECBKM reset"
    );
    assert!(
        modes
            .feed(b"\x1b[?2033h")
            .modes
            .is_some_and(|flags| flags.visibility),
        "mode 2033 asks for the reports"
    );
    assert_eq!(
        modes.feed(b"\x1bc").modes,
        Some(Flags::default()),
        "a reset clears both, as it clears the mouse's"
    );
    assert!(
        modes.feed(b"\x1b[?2033l").modes.is_none(),
        "a mode already clear changes nothing"
    );
}

#[test]
fn a_visibility_query_is_read_across_reads() {
    let mut modes = Scanner::default();
    let news = modes.feed(b"\x1b[?998n");
    assert!(news.asked, "CSI ? 998 n asks now");
    assert_eq!(news.modes, None, "a query sets no mode");
    assert!(!modes.feed(b"\x1b[?999n").asked, "999 is the report");
    assert!(modes.feed(b"\x1b[?998h").modes.is_none(), "998 is no mode");
    assert!(!modes.feed(b"\x1b[?99").asked, "half a query asks nothing");
    assert!(modes.feed(b"8n").asked, "the rest of it asks");
}

#[test]
fn a_batch_of_synchronized_updates_follows_mode_2026() {
    let mut modes = Scanner::default();
    let news = modes.feed(b"\x1b[?2026h");
    assert_eq!(news.sync, Some(true), "a batch begins");
    assert_eq!(news.modes, None, "a batch is no mode the view keeps");
    assert_eq!(
        modes.feed(b"text\x1b[?2026").sync,
        None,
        "half a sequence changes nothing"
    );
    assert_eq!(
        modes.feed(b"l").sync,
        Some(false),
        "the batch ends across reads"
    );
    assert_eq!(
        modes.feed(b"\x1b[?2026h\x1b[?2026l").sync,
        None,
        "a batch begun and ended in one read holds nothing"
    );
    modes.feed(b"\x1b[?67h\x1b[?2026h");
    let news = modes.feed(b"\x1bc");
    assert_eq!(news.sync, Some(false), "a reset ends the batch");
    assert_eq!(news.modes, Some(Flags::default()), "the modes go with it");
}

#[test]
fn a_visibility_report_names_what_the_view_stands_in() {
    assert_eq!(visibility(true), b"\x1b[?999;1n");
    assert_eq!(visibility(false), b"\x1b[?999;2n");
}

#[test]
fn a_2026_query_is_read_and_other_queries_pass_by() {
    let mut modes = Scanner::default();
    assert!(
        modes.feed(b"\x1b[?2026$p").sync_asked,
        "the query is read, the batch's state is the view's"
    );
    assert!(modes.feed(b"\x1b[?2026h").sync.is_some());
    assert!(modes.feed(b"\x1b[?2026$p").sync_asked, "the query asks");
    assert!(
        !modes.feed(b"\x1b[?1000$p").sync_asked,
        "another mode's query passes by"
    );
    assert!(!modes.feed(b"\x1b[!p").sync_asked, "DECSTR is no query");
    assert!(!modes.feed(b"\x1b[?2026$").sync_asked, "not whole, yet");
    assert!(modes.feed(b"p").sync_asked, "a query split across reads");
    assert_eq!(sync_report(true), b"\x1b[?2026;1$y", "a batch stands");
    assert_eq!(sync_report(false), b"\x1b[?2026;2$y", "none does");
}

#[test]
fn mouse_modes_read_through_controls_as_the_parser_does() {
    use crate::term::mouse::{Format, Tracking};
    let mut modes = Scanner::default();
    modes.feed(b"\x1b[?1000\x00h\x1b[?1006");
    modes.feed(b"\x00h");
    let on = MouseMode {
        tracking: Tracking::Normal,
        format: Format::Sgr,
    };
    assert_eq!(
        modes.flags.mouse, on,
        "NUL runs inside a sequence, across reads too"
    );
    modes.feed(b"\x1b[?1000\x00l\x1b[?1006\x7f\xc3\xa9l");
    assert_eq!(
        modes.flags.mouse,
        MouseMode::default(),
        "DEL and high bytes are skipped"
    );
    modes.feed(b"\x1b\x07[?1002;12:9");
    modes.feed(b"9:1;9h");
    assert_eq!(
        modes.flags.mouse.tracking,
        Tracking::X10,
        "subparameters are skipped"
    );
    modes.feed(b"\x1b[?1003\x18h\x1b[?1003\x1ah");
    assert_eq!(
        modes.flags.mouse.tracking,
        Tracking::X10,
        "CAN and SUB cancel"
    );
    let normal = |subparameters: usize| {
        [b"\x1b[?1000".as_slice(), &b":0".repeat(subparameters), b"h"].concat()
    };
    modes.feed(&normal(32));
    assert_eq!(
        modes.flags.mouse.tracking,
        Tracking::X10,
        "33 values: vte drops it"
    );
    modes.feed(&normal(31));
    assert_eq!(
        modes.flags.mouse.tracking,
        Tracking::Normal,
        "32 values hold"
    );
}

#[test]
fn an_ansi_mode_query_names_its_mode_and_a_private_one_stays_a_sync_query() {
    let mut modes = Scanner::default();
    assert_eq!(modes.feed(b"\x1b[4$p").decrqm, Some(4), "insert");
    assert_eq!(modes.feed(b"\x1b[20$p").decrqm, Some(20), "line feed");
    assert_eq!(
        modes.feed(b"\x1b[255$p").decrqm,
        Some(255),
        "a mode it does not track"
    );
    assert!(
        modes.feed(b"\x1b[?2026$p").decrqm.is_none(),
        "a private query is the batch's, not an ANSI mode's"
    );
    assert!(
        !modes.feed(b"\x1b[4$p").sync_asked,
        "an ANSI query asks no batch"
    );
}
