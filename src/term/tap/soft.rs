//! A soft terminal reset, `CSI ! p`: vte drops it whole, so the tap spells it out as the sequences the parser does read.

/// The sequence a program sends.
pub(super) const RESET: &[u8] = b"\x1b[!p";

/// What a soft reset asks for, in sequences alacritty knows: the keypad, the editing and cursor modes, the charsets and the attributes.
pub(super) const EXPANSION: &[u8] =
    b"\x1b>\x1b[4l\x1b[20l\x1b[?1l\x1b[?6l\x1b[?7h\x1b[?25h\x1b[0 q\x1b(B\x1b)B\x0f\x1b[0m";

/// `bytes` with every soft reset spelled out; none when it holds none, so a read without one copies nothing.
pub(super) fn expand(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut rest = bytes;
    let mut out = None;
    while let Some(at) = rest.windows(RESET.len()).position(|window| window == RESET) {
        let out = out.get_or_insert_with(|| Vec::with_capacity(bytes.len()));
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(EXPANSION);
        rest = &rest[at + RESET.len()..];
    }
    let mut out = out?;
    out.extend_from_slice(rest);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_soft_reset_is_spelled_out_where_it_stands() {
        assert_eq!(expand(RESET).as_deref(), Some(EXPANSION));
        let surrounded = expand(b"a\x1b[!pb").expect("one is spelled");
        assert_eq!(&surrounded[..1], b"a");
        assert_eq!(&surrounded[1..1 + EXPANSION.len()], EXPANSION);
        assert_eq!(&surrounded[1 + EXPANSION.len()..], b"b");
    }

    #[test]
    fn a_read_without_one_copies_nothing() {
        assert!(expand(b"").is_none());
        assert!(expand(b"plain text, and \x1b[1m an attribute").is_none());
        assert!(
            expand(b"\x1b[!").is_none(),
            "half a reset is left to the parser, which drops it as before"
        );
    }

    #[test]
    fn every_reset_in_a_read_is_spelled() {
        let two = expand(b"\x1b[!p\x1b[!p").expect("both are spelled");
        assert_eq!(two.len(), EXPANSION.len() * 2);
    }

    #[test]
    fn a_screen_keeps_its_text_and_loses_the_attribute_the_reset_ends() {
        use alacritty_terminal::{
            event::VoidListener,
            index::{Column, Line, Point},
            term::{Config, Term, cell::Flags, test::TermSize},
            vte::ansi::Processor,
        };

        // Bold "one", a soft reset, then " two" with no attribute asked for.
        let program = b"\x1b[1mone\x1b[!p two";
        let mut dropped = Term::new(Config::default(), &TermSize::new(10, 2), VoidListener);
        let mut spelled = Term::new(Config::default(), &TermSize::new(10, 2), VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut dropped, program);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut spelled, &expand(program).expect("it holds one"));

        let text = |term: &Term<VoidListener>| {
            (0..8)
                .map(|column| term.grid()[Point::new(Line(0), Column(column))].c)
                .collect::<String>()
        };
        assert_eq!(
            text(&dropped).trim_end(),
            "one two",
            "the screen is not cleared"
        );
        assert_eq!(
            text(&spelled).trim_end(),
            "one two",
            "and neither is the one spelled out"
        );
        let bold = |term: &Term<VoidListener>, column| {
            term.grid()[Point::new(Line(0), Column(column))]
                .flags
                .contains(Flags::BOLD)
        };
        assert!(bold(&dropped, 4), "vte drops the reset, so bold carries on");
        assert!(
            !bold(&spelled, 4),
            "the spelled reset ends it, as a soft reset must"
        );
    }

    #[test]
    fn the_expansion_asks_for_what_a_soft_reset_does() {
        // The keypad back to numeric, the charset to ASCII, and no attribute left standing.
        for needed in [&b"\x1b>"[..], b"\x1b(B", b"\x0f", b"\x1b[0m", b"\x1b[?7h"] {
            assert!(
                EXPANSION
                    .windows(needed.len())
                    .any(|window| window == needed),
                "{needed:?} is part of it"
            );
        }
        assert!(
            !EXPANSION.windows(4).any(|window| window == b"\x1b[r"),
            "the scrolling margins are left alone: resetting them homes the cursor, which a soft reset must not do"
        );
    }
}
