use super::*;
use crate::term::mouse::MouseMode;

/// What the scanner finds in `chunks`, each one read: a body, or `RESET`.
fn scan(chunks: &[&[u8]]) -> Vec<String> {
    let mut scanner = Osc::default();
    let mut found = Vec::new();
    for chunk in chunks {
        scanner.feed(chunk, &mut |thing| {
            found.push(match thing {
                Found::Osc(body, _) => String::from_utf8(body.to_vec()).expect("utf-8"),
                Found::Reset => "RESET".into(),
                Found::Push => "PUSH".into(),
                Found::Pop => "POP".into(),
                Found::Graphics(_) => "GRAPHICS".into(),
                Found::CellSize => "CELLSIZE".into(),
                Found::Version => "VERSION".into(),
            })
        });
    }
    found
}

#[test]
fn finds_a_full_reset_between_bodies() {
    assert_eq!(
        scan(&[b"\x1b]0;a\x07\x1bc\x1b", b"c\x1b]0;b\x1b\\"]),
        ["0;a", "RESET", "RESET", "0;b"]
    );
    assert!(
        scan(&[b"\x1b[c\x1b]0;c"]).is_empty(),
        "DA1 and an unfinished body"
    );
    // vte passes DEL and high bytes by in an escape, and the reset still comes.
    assert_eq!(scan(&[b"\x1b\x7fc\x1b\xff", b"c"]), ["RESET", "RESET"]);
}

#[test]
fn a_sequence_counts_from_osc_through_st_skipped_controls_too() {
    let mut lengths = Vec::new();
    let mut osc = b"\x1b]7501;".to_vec();
    osc.extend([0; 5000]);
    osc.extend_from_slice(b"state=done\x07\x1b]0;t\x1b\\");
    Osc::default().feed(&osc, &mut |found| {
        if let Found::Osc(body, length) = found {
            lengths.push((body.len(), length));
        }
    });
    assert_eq!(lengths, [(15, 5018), (3, 7)]);
}

#[test]
fn finds_each_osc_body_across_reads_ended_as_vte_ends_it() {
    assert_eq!(scan(&[b"ab\x1b]7;file:///a\x07cd"]), ["7;file:///a"]);
    assert_eq!(
        scan(&[b"\x1b]7;file:", b"///b\x1b", b"\\"]),
        ["7;file:///b"]
    );
    assert_eq!(
        scan(&[b"\x1b", b"]133;A\x07\x1b]0;t\x1b\\"]),
        ["133;A", "0;t"]
    );
    assert_eq!(scan(&[b"\x1b]7;x\x18\x1b]7;y\x1a"]), ["7;x", "7;y"]);
    assert_eq!(scan(&[b"\x1b]7;cut\x1b]133;D;1\x07"]), ["7;cut", "133;D;1"]);
    assert_eq!(scan(&[b"\x1b]0;t\x1b[31m"]), ["0;t"]);
}

#[test]
fn controls_vte_skips_stay_out_of_a_body() {
    assert_eq!(scan(&[b"\x1b\x00]1\x0033;\x1fA\x07"]), ["133;A"]);
    assert_eq!(scan(&[b"\x1b[31m\x1bc"]), ["RESET"]);
}

#[test]
fn an_overlong_body_is_dropped() {
    let mut long = b"\x1b]7;".to_vec();
    long.extend(std::iter::repeat_n(b'a', MOST + 1));
    long.push(0x07);
    assert!(scan(&[&long]).is_empty());
    assert_eq!(scan(&[&long, b"\x1b]7;b\x07"]), ["7;b"]);
}

#[test]
fn an_osc_99_body_holds_its_metadata_and_a_full_payload() {
    let osc = |length: usize| [&b"\x1b]99;"[..], &vec![b'a'; length - 3], b"\x07"].concat();
    assert_eq!(scan(&[&osc(notify::BODY)]).concat().len(), notify::BODY);
    assert!(scan(&[&osc(notify::BODY + 1)]).is_empty());
}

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
fn a_visibility_report_names_what_the_view_stands_in() {
    assert_eq!(visibility(true), b"\x1b[?999;1n");
    assert_eq!(visibility(false), b"\x1b[?999;2n");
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
fn a_local_uri_gives_its_decoded_folder() {
    assert_eq!(
        folder(b"file:///tmp/ely%20dir"),
        Some(PathBuf::from("/tmp/ely dir"))
    );
    assert_eq!(folder(b"file://localhost/x"), Some(PathBuf::from("/x")));
    let host = gethostname::gethostname().into_string().expect("host");
    let named = format!("file://{host}/y");
    assert_eq!(folder(named.as_bytes()), Some(PathBuf::from("/y")));
    assert_eq!(
        folder("file:///%E4%B8%AD".as_bytes()),
        Some(PathBuf::from("/中"))
    );
}

#[test]
fn kitty_shell_cwd_keeps_its_path_as_it_stands() {
    let host = gethostname::gethostname().into_string().expect("host");
    // Kitty's integration sends `$PWD` unencoded, so a `%` in a name stays one.
    let kitty = format!("kitty-shell-cwd://{host}/tmp/100%20off");
    assert_eq!(
        folder(kitty.as_bytes()),
        Some(PathBuf::from("/tmp/100%20off"))
    );
    assert_eq!(
        folder(b"kitty-shell-cwd://elsewhere.invalid/tmp"),
        None,
        "another host's folder is none"
    );
    let raw = [
        format!("kitty-shell-cwd://{host}/").into_bytes(),
        vec![0xFF],
    ]
    .concat();
    assert_eq!(folder(&raw), None, "a path not in UTF-8 is none");
}

#[test]
fn other_hosts_and_bad_uris_give_none() {
    assert_eq!(folder(b"file://elsewhere.invalid/tmp"), None);
    assert_eq!(folder(b"http://x/y"), None);
    assert_eq!(folder(b"file:///%FF"), None);
}

/// vte's own reading of `bytes`, under the same mode rules.
fn parsed(bytes: &[u8]) -> Flags {
    use alacritty_terminal::vte::{Params, Parser, Perform};
    struct Modes(Flags);
    impl Perform for Modes {
        fn csi_dispatch(&mut self, params: &Params, between: &[u8], ignore: bool, action: char) {
            if !ignore && between == b"?" && matches!(action, 'h' | 'l') {
                for param in params.iter() {
                    let mode = u32::from(param[0]);
                    match mode {
                        67 => self.0.backarrow = action == 'h',
                        2033 => self.0.visibility = action == 'h',
                        mode => self.0.mouse.apply(mode, action == 'h'),
                    }
                }
            }
        }

        fn esc_dispatch(&mut self, between: &[u8], _: bool, byte: u8) {
            if between.is_empty() && byte == b'c' {
                self.0 = Flags::default();
            }
        }
    }
    let mut modes = Modes(Flags::default());
    Parser::new().advance(&mut modes, bytes);
    modes.0
}

#[test]
fn the_tap_reads_mouse_modes_as_vte_does_byte_by_byte() {
    let cases: [&[u8]; 11] = [
        b"\x1b[?67h\x1b[?2033h\x1b[?67;2033l\x1b[?2033h\x1b[?67h",
        b"\x1b[?1000;1006h\x1b[?1000\x00l",
        b"\x1b[?1000\x00h\x1b[?1006h\x1b[?1005\x0bh",
        b"\x1b\x00\x7f[?\x07100\xc3\xa90h\x1b[?1006\x08l",
        b"\x1b[?1002;12:99:1;9h\x1b[?:9h",
        b"\x1b[?1003\x18h\x1b[?1003\x1ah\x1b[?1003\x1b[?1002h",
        b"\x1b[?9h\x1b[?1000$h\x1b[?1000<h\x1b[>1000h\x1b[1000h",
        b"\x1b]0;x\x1b[?1000h\x07\x1bP?9h\x1b\\\x1b(c\x1bc",
        b"\x1b[?1000h\x1b[?1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;30;31;1003h",
        b"\x1b[?1000h\x1b[?1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;30;31;32;1003l",
        b"\x1b[?65537;1000h\x1b[?01002h\x1b[?h\x1b[?;1003h",
    ];
    let values = |subparameters: usize| {
        [
            b"\x1b[?1000h\x1b[?1003".as_slice(),
            &b":0".repeat(subparameters),
            b"h",
        ]
        .concat()
    };
    for case in cases
        .map(<[u8]>::to_vec)
        .into_iter()
        .chain([values(31), values(32)])
    {
        let case = case.as_slice();
        let mut modes = Scanner::default();
        for end in 1..=case.len() {
            modes.feed(&case[end - 1..end]);
            assert_eq!(modes.flags, parsed(&case[..end]), "{case:?} to byte {end}");
        }
    }
}

#[test]
fn a_kitty_graphics_apc_scans_as_graphics() {
    // yazi's capability query, the body the terminal sees after the `ESC _ G` and before `ESC \`.
    let query = b"\x1b_Gi=278941603,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\";
    assert_eq!(scan(&[query]), ["GRAPHICS"]);
    // An overlong APC body is dropped, like an OSC body, and the next sequence still scans.
    let mut long = b"\x1b_Gi=1;a=t;".to_vec();
    long.extend(std::iter::repeat_n(b'a', super::GRAPHIC + 1));
    long.extend_from_slice(b"\x1b\\");
    assert_eq!(
        scan(&[&long, b"\x1b]0;t\x1b\\"]),
        ["0;t"],
        "the APC dropped, the OSC stayed"
    );
    // At the boundary: a body of just under GRAPHIC bytes stays, GRAPHIC drops it.
    let prefix = b"\x1b_G";
    let suffix = b"\x1b\\";
    let at = [
        prefix.as_slice(),
        &vec![b'a'; super::GRAPHIC - 1],
        suffix.as_slice(),
    ]
    .concat();
    assert_eq!(scan(&[&at]), ["GRAPHICS"]);
    let over = [
        prefix.as_slice(),
        &vec![b'a'; super::GRAPHIC],
        suffix.as_slice(),
    ]
    .concat();
    assert!(scan(&[&over]).is_empty(), "GRAPHIC bytes drops the APC");
    // BEL and CAN end an APC as they do an OSC.
    assert_eq!(scan(&[b"\x1b_Ga=d\x07"]), ["GRAPHICS"]);
    assert_eq!(scan(&[b"\x1b_Ga=d\x18\x1b]0;t\x1b\\"]), ["GRAPHICS", "0;t"]);
}

/// yazi sends exactly this: `a=T` with `z=-1` and `C=1`, no `i=`, and no placeholder cells at all.
#[test]
fn yazi_transmits_and_the_terminal_anchors_it() {
    let body = b"\x1b_Gq=2,a=T,z=-1,C=1,f=24,s=2,v=2,m=0;".to_vec();
    // Four pixels of RGB, enough for `f=24` with `s=2,v=2`.
    let pixels = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 12]);
    let bytes = [body, pixels.into_bytes(), b"\x1b\\".to_vec()].concat();
    let mut scanner = Osc::default();
    let mut bodies = Vec::new();
    scanner.feed(&bytes, &mut |thing| match thing {
        Found::Graphics(body) => bodies.push(body.to_vec()),
        // The tap claims no other sequence from a transmit.
        Found::Osc(..)
        | Found::Reset
        | Found::Push
        | Found::Pop
        | Found::CellSize
        | Found::Version => {
            panic!("the tap claimed what the grid needs")
        }
    });
    use crate::term::graphics::{self, Graphics};
    let mut graphics = Graphics::default();
    let reply = graphics.apply(graphics::read(&bodies.remove(0)), 0, (9, 4));
    assert!(reply.is_none(), "a transmit asks no reply");
    let held: Vec<_> = graphics.shown().collect();
    assert_eq!(held.len(), 1, "the image is stored whole");
    let size = held[0].image.size(0);
    assert_eq!((size.width.0, size.height.0), (2, 2), "its `s`/`v` size");
    let placed: Vec<_> = graphics.placed().map(|(at, _)| *at).collect();
    assert_eq!(placed.len(), 1, "`a=T` places it");
    assert_eq!((placed[0].line, placed[0].column), (9, 4), "at the cursor");
    assert_eq!(
        placed[0].cells, None,
        "it named no cells, so its own pixels decide them"
    );
}

#[test]
fn a_program_asking_the_cell_size_or_the_version_gets_a_reply() {
    // yazi asks both before it draws images, and waits for the answers.
    assert_eq!(scan(&[b"\x1b[16t"]), ["CELLSIZE"]);
    assert_eq!(scan(&[b"\x1b[>q"]), ["VERSION"]);
    // 22 t and 23 t still name the title stack, not a cell size.
    assert_eq!(scan(&[b"\x1b[22t\x1b[23t"]), ["PUSH", "POP"]);
    // A plain `q` and a private 16 t are neither.
    assert!(scan(&[b"\x1b[q"]).is_empty());
    assert!(scan(&[b"\x1b[>16t"]).is_empty());
}

/// DECSCUSR is `CSI n SP q`: the space is an intermediate, so it is no version query.
/// The tap's first answer to it was `DCS >|ELYTerminal ST`, which the shell read as typing —
/// "nalnal" — and each redraw asked again.
#[test]
fn decscusr_is_no_version_query() {
    assert!(scan(&[b"\x1b[6 q"]).is_empty(), "DECSCUSR 6");
    assert!(scan(&[b"\x1b[2 q"]).is_empty(), "DECSCUSR 2");
    // Any other intermediate makes another sequence too.
    assert!(scan(&[b"\x1b[?22 q"]).is_empty());
    assert!(scan(&[b"\x1b[0!q"]).is_empty());
    // The version query itself still reads.
    assert_eq!(scan(&[b"\x1b[>q"]), ["VERSION"]);
    // A private marker or an intermediate clears the first parameter: no Push from a marked 22.
    assert!(scan(&[b"\x1b[?22t"]).is_empty());
    assert!(scan(&[b"\x1b[22 t"]).is_empty());
    assert_eq!(scan(&[b"\x1b[22t"]), ["PUSH"]);
}

#[test]
fn finds_the_title_stack_s_push_and_pop_as_vte_reads_them() {
    assert_eq!(scan(&[b"\x1b[22;0t\x1b[23;2t"]), ["PUSH", "POP"]);
    assert_eq!(
        scan(&[b"\x1b[2", b"2:1\x07t\x1b[23t"]),
        ["PUSH", "POP"],
        "across reads, a control run"
    );
    for other in [
        &b"\x1b[?22t"[..],
        b"\x1b[22$t",
        b"\x1b[1;22t",
        b"\x1b[t",
        b"\x1b[22\x18t",
        b"\x1b[24t",
    ] {
        assert!(
            scan(&[other]).is_empty(),
            "{}",
            String::from_utf8_lossy(other)
        );
    }
    let mut many = b"\x1b[22".to_vec();
    many.extend(std::iter::repeat_n(&b";1"[..], 32).flatten());
    many.push(b't');
    assert!(scan(&[&many]).is_empty(), "vte drops one past 32 fields");
    assert_eq!(
        scan(&[b"\x1b[22t\x1b]2;t\x07\x1b[23t"]),
        ["PUSH", "2;t", "POP"]
    );
}

#[test]
fn a_title_s_body_holds_65536_bytes_and_another_s_4096() {
    let osc = |number: &str, length: usize| {
        [
            format!("\x1b]{number};").as_bytes(),
            &vec![b'a'; length],
            b"\x07",
        ]
        .concat()
    };
    let longest = scan(&[&osc("2", titles::LONGEST - 2)]);
    assert_eq!(longest.concat().len(), titles::LONGEST);
    assert!(scan(&[&osc("0", titles::LONGEST - 1)]).is_empty());
    assert!(
        scan(&[&osc("7", MOST - 1)]).is_empty(),
        "another stays at 4096"
    );
}

#[test]
fn a_reset_takes_the_images_the_read_carried_before_it() {
    use futures::channel::mpsc::unbounded;

    let (events, _channel) = unbounded();
    let (mut kitty, mut titles) = (notify::Kitty::default(), Titles::default());
    let mut last = None;
    let mut drawings = vec![b"Gi=1,a=t,f=32;AAAA".to_vec()];
    super::report(
        Found::Reset,
        &events,
        1,
        &mut last,
        &mut kitty,
        &mut titles,
        &mut drawings,
    );
    assert!(
        drawings.is_empty(),
        "an image found before the reset goes with the terminal it resets"
    );
}
