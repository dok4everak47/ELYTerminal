//! What a transmission parses to, its chunks, and the answers it gets.

use super::*;

#[test]
fn reads_each_action_the_terminal_takes() {
    assert!(matches!(
        read(b"i=1,a=t,f=32;"),
        Some(Command::Take {
            action: Action::Transmit {
                id: Some(1),
                format: 32,
                ..
            },
            ..
        })
    ));
    assert!(matches!(
        read(b"i=2,a=p"),
        Some(Command::Take {
            action: Action::Place { id: Some(2), .. },
            ..
        })
    ));
    assert!(matches!(
        read(b"a=d,d=I,i=3"),
        Some(Command::Take {
            action: Action::Delete {
                at: Where::Image(3),
                data: true
            },
            ..
        })
    ));
    assert!(matches!(
        read(b"a=d,d=A"),
        Some(Command::Take {
            action: Action::Delete {
                at: Where::All,
                data: true
            },
            ..
        })
    ));
    assert!(
        matches!(read(b"a=d"), Some(Command::Refuse { .. })),
        "a delete that names no d= says nothing it could take"
    );
    assert!(matches!(
        read(b"i=9,a=q"),
        Some(Command::Take {
            action: Action::Query { id: Some(9) },
            ..
        })
    ));
    assert!(
        matches!(read(b"i=1,a=c"), Some(Command::Refuse { .. })),
        "an action this terminal does not do is refused, not dropped"
    );
}

/// Applies a command as a program's would, the cell 8 by 16 pixels, so each test names only where its cursor stands.
#[test]
fn yazi_capability_probe_gets_ok() {
    // yazi's exact query (yazi-tty/src/sequence/query.rs) as the scanner hands it: `G` then the fields.
    let body = "Gi=278941603,s=1,v=1,a=q,t=d,f=24;AAAA";
    assert_eq!(
        graphics_reply(body),
        "\x1b_Gi=278941603;OK\x1b\\",
        "yazi sets kgp only when this reply carries its id"
    );
}

#[test]
fn chunks_build_an_image_as_they_arrive() {
    let mut graphics = Graphics::default();
    let first = STANDARD.encode(&rgba()[..8]);
    let last = STANDARD.encode(&rgba()[8..]);
    // The first chunk names the id, format and size; the rest are bare `m=` chunks.
    assert!(
        apply(
            &mut graphics,
            read(format!("i=1,a=T,f=32,s=2,v=2,m=1;{first}").as_bytes()),
            0,
            (4, 7)
        )
        .is_none()
    );
    assert!(images(&graphics).is_empty(), "a chunk is not yet an image");
    // A continuation chunk: no `a=`, `i=`, `f=`, `s=` or `v=`; it inherits the last header.
    apply(
        &mut graphics,
        read(format!("m=0;{last}").as_bytes()),
        0,
        (4, 7),
    );
    let image = &images(&graphics)[0];
    assert_eq!(image.image.frame_count(), 1);
    let pixels = image.image.size(0);
    assert_eq!((pixels.width.0, pixels.height.0), (2, 2));
    assert_eq!(
        placed(&graphics),
        vec![(1, None, 4, 7, None)],
        "`a=T` stands where the cursor stood; its own pixels decide the cells it takes"
    );
    // A delete drops it.
    apply(&mut graphics, read(b"a=d,d=I,i=1"), 0, (0, 0));
    assert!(images(&graphics).is_empty());
}

#[test]
fn a_transmit_with_no_id_takes_no_header_from_the_image_before_it() {
    let mut graphics = Graphics::default();
    // First a PNG with an id, as `f=100` carries its own size.
    let png = STANDARD.encode(PNG);
    apply(
        &mut graphics,
        read(format!("i=7,a=T,f=100;{png}").as_bytes()),
        7,
        (1, 1),
    );
    // Then exactly what yazi sends: `a=T`, no `i=`, raw RGB with `s`/`v`.
    let rgb = STANDARD.encode([9u8; 2 * 3 * 3]);
    apply(
        &mut graphics,
        read(format!("a=T,C=1,f=24,s=3,v=2;{rgb}").as_bytes()),
        9,
        (6, 4),
    );
    let held = images(&graphics);
    assert_eq!(
        held.len(),
        2,
        "the second stands on its own, not folded into image 7"
    );
    let second = &placed(&graphics)
        .into_iter()
        .find(|at| at.2 == 6 && at.3 == 4)
        .expect("the second stands where its own cursor stood");
    assert_eq!(second.4, None, "it named no cells, so its pixels decide");
    let size = held
        .iter()
        .find(|shown| shown.id == second.0)
        .expect("its image is held")
        .image
        .size(0);
    assert_eq!(
        (size.width.0, size.height.0),
        (3, 2),
        "read as `f=24` at its own `s`/`v`, not as the PNG before it"
    );
}

#[test]
fn a_continuation_chunk_still_inherits_its_header() {
    let mut graphics = Graphics::default();
    let pixels = (0..12).flat_map(|_| [0u8, 0, 255, 255]).collect::<Vec<_>>();
    let first = STANDARD.encode(&pixels[..24]);
    let last = STANDARD.encode(&pixels[24..]);
    apply(
        &mut graphics,
        read(format!("i=3,a=T,f=32,s=3,v=4,m=1;{first}").as_bytes()),
        0,
        (0, 0),
    );
    // No action letter: it inherits the id, format and size above.
    apply(
        &mut graphics,
        read(format!("m=0;{last}").as_bytes()),
        0,
        (0, 0),
    );
    let held = images(&graphics);
    assert_eq!(held.len(), 1, "the two chunks are one image");
    let size = held[0].image.size(0);
    assert_eq!((size.width.0, size.height.0), (3, 4));
}

#[test]
fn a_query_replies_ok_and_reset_clears() {
    assert_eq!(graphics_reply("i=5,a=q"), format!("\x1b_Gi=5;OK\x1b\\"));
    let mut graphics = Graphics::default();
    let pixels = STANDARD.encode(rgba());
    apply(
        &mut graphics,
        read(format!("a=t,f=32;{pixels}").as_bytes()),
        0,
        (0, 0),
    );
    assert_eq!(images(&graphics).len(), 1);
    graphics.reset();
    assert!(images(&graphics).is_empty());
}

#[test]
fn yazi_transmits_without_an_id_and_gets_the_foreground_pid() {
    // yazi sends no `i=`, so the terminal assigns one from the pid it names on the wire.
    let foreground = 0x1234_5678;
    let mut graphics = Graphics::default();
    // `f=32` RGBA with `s=3,v=4` needs 48 bytes of pixels; split them into two chunks.
    let pixels = (0..12).flat_map(|_| [0u8, 0, 255, 255]).collect::<Vec<_>>();
    let first = STANDARD.encode(&pixels[..24]);
    let last = STANDARD.encode(&pixels[24..]);
    apply(
        &mut graphics,
        read(format!("a=T,f=32,s=3,v=4,m=1;{first}").as_bytes()),
        foreground,
        (2, 5),
    );
    apply(
        &mut graphics,
        read(format!("m=0;{last}").as_bytes()),
        foreground,
        (2, 5),
    );
    let held = images(&graphics);
    let pixels = held
        .first()
        .expect("the image is stored, whatever id it took");
    let size = pixels.image.size(0);
    assert_eq!((size.width.0, size.height.0), (3, 4));
    assert_eq!(
        placed(&graphics),
        vec![(pixels.id, None, 2, 5, None)],
        "it stands where the cursor stood"
    );
}

/// yazi's virtual placement: `a=T,C=1,U=1` waits for the grid's placeholders, not the cursor.
#[test]
fn every_command_that_names_an_id_is_answered() {
    assert_eq!(
        graphics_reply("i=7,a=q"),
        "\x1b_Gi=7;OK\x1b\\",
        "a query says the protocol stands"
    );
    assert_eq!(
        graphics_reply("i=3,a=c"),
        "\x1b_Gi=3;ENOTSUP: no action c\x1b\\",
        "an action this terminal does not do names itself"
    );
    assert_eq!(
        graphics_reply("i=4,a=p"),
        "\x1b_Gi=4;ENOENT: image not found\x1b\\",
        "a place of an image it never held"
    );
    assert_eq!(
        graphics_reply("i=5,a=t,f=32;AAAA"),
        "\x1b_Gi=5;EINVAL: the data is no image\x1b\\",
        "three bytes are no 2 by 2 image"
    );
    assert_eq!(
        graphics_reply("i=6,a=t,f=32;"),
        "\x1b_Gi=6;EINVAL: image data incomplete\x1b\\",
        "a transmission of no data"
    );
    assert_eq!(
        graphics_reply("i=8,a=t,f=32;no base64!"),
        "\x1b_Gi=8;EINVAL: the data is no base64\x1b\\"
    );
}

#[test]
fn a_command_that_names_no_id_is_answered_nothing() {
    assert!(
        reply_to("a=d").is_none(),
        "a delete of every image names no id"
    );
    assert!(
        reply_to("a=t,f=32;AAAA").is_none(),
        "an image the terminal names itself carries the foreground's pid, no id a program could use"
    );
    assert!(
        reply_to("a=c").is_none(),
        "a refusal that could name no id answers none"
    );
}

#[test]
fn quiet_leaves_out_the_answers_it_names() {
    assert!(
        reply_to("i=1,a=q,q=1").is_none(),
        "q=1 silences the OK a command earned"
    );
    assert!(
        reply_to("i=1,a=c,q=1").is_some(),
        "q=1 leaves a failure its answer"
    );
    assert!(reply_to("i=1,a=q,q=2").is_none());
    assert!(
        reply_to("i=1,a=c,q=2").is_none(),
        "q=2 silences a failure too"
    );
    assert!(
        reply_to("i=1,a=q,q=9").is_none(),
        "past two is silence, as kitty reads it"
    );
}

#[test]
fn a_chunked_transmission_is_answered_once_at_its_end() {
    let mut graphics = Graphics::default();
    let pixels = rgba();
    let (first, last) = (STANDARD.encode(&pixels[..8]), STANDARD.encode(&pixels[8..]));
    assert!(
        apply(
            &mut graphics,
            read(format!("i=2,a=t,f=32,s=2,v=2,m=1;{first}").as_bytes()),
            0,
            (0, 0)
        )
        .is_none(),
        "a chunk in flight answers nothing"
    );
    let said = apply(
        &mut graphics,
        read(format!("m=0;{last}").as_bytes()),
        0,
        (0, 0),
    )
    .expect("the chunk that ends it answers");
    assert_eq!(
        String::from_utf8(said).expect("utf-8"),
        "\x1b_Gi=2;OK\x1b\\",
        "under the id its first chunk named"
    );
}

#[test]
fn a_continuation_chunk_keeps_the_quiet_its_transmission_asked_for() {
    // Answering the last chunk of a `q=2` transmission put an OK in yazi's keys.
    let mut graphics = Graphics::default();
    let pixels = rgba();
    let (first, last) = (STANDARD.encode(&pixels[..8]), STANDARD.encode(&pixels[8..]));
    assert!(
        apply(
            &mut graphics,
            read(format!("i=4,a=t,f=32,s=2,v=2,m=1,q=2;{first}").as_bytes()),
            0,
            (0, 0)
        )
        .is_none()
    );
    assert!(
        apply(
            &mut graphics,
            read(format!("m=0;{last}").as_bytes()),
            0,
            (0, 0)
        )
        .is_none(),
        "a chunk that names no q keeps the transmission's"
    );
    assert_eq!(images(&graphics).len(), 1, "and the image still arrives");
}

#[test]
fn a_chunk_that_names_its_own_quiet_wins() {
    let mut graphics = Graphics::default();
    let pixels = rgba();
    let (first, last) = (STANDARD.encode(&pixels[..8]), STANDARD.encode(&pixels[8..]));
    apply(
        &mut graphics,
        read(format!("i=5,a=t,f=32,s=2,v=2,m=1,q=2;{first}").as_bytes()),
        0,
        (0, 0),
    );
    let said = apply(
        &mut graphics,
        read(format!("m=0,q=0;{last}").as_bytes()),
        0,
        (0, 0),
    )
    .expect("the chunk that ends it asked for the OK after all");
    assert_eq!(
        String::from_utf8(said).expect("utf-8"),
        "\x1b_Gi=5;OK\x1b\\"
    );
}

#[test]
fn a_new_transmission_keeps_no_quiet_from_the_one_before_it() {
    let mut graphics = Graphics::default();
    let png = STANDARD.encode(PNG);
    // A chunked transmission that asked for silence...
    apply(
        &mut graphics,
        read(format!("i=6,a=t,f=100,m=1,q=2;{png}").as_bytes()),
        0,
        (0, 0),
    );
    apply(&mut graphics, read(b"m=0;"), 0, (0, 0));
    // ...then a fresh one with no q, which is answered as any command that names no q is.
    let said = apply(
        &mut graphics,
        read(format!("a=t,i=7,f=100;{png}").as_bytes()),
        0,
        (0, 0),
    )
    .expect("a new transmission is no continuation");
    assert_eq!(
        String::from_utf8(said).expect("utf-8"),
        "\x1b_Gi=7;OK\x1b\\"
    );
}

#[test]
fn a_program_holds_no_more_than_eight_images_half_sent() {
    let mut graphics = Graphics::default();
    let pixels = STANDARD.encode([0u8; 12]);
    // Eight transmissions open and never finished, each under its own id.
    for id in 1..=8u32 {
        let said = apply(
            &mut graphics,
            read(format!("i={id},a=t,f=32,s=1,v=1,m=1;{pixels}").as_bytes()),
            0,
            (0, 0),
        );
        assert!(said.is_none(), "a half-sent image answers nothing");
    }
    // The ninth is refused rather than kept beside them.
    let said = apply(
        &mut graphics,
        read(format!("i=9,a=t,f=32,s=1,v=1,m=1;{pixels}").as_bytes()),
        0,
        (0, 0),
    );
    assert_eq!(
        String::from_utf8(said.expect("it answers")).expect("utf-8"),
        "\x1b_Gi=9;EINVAL: too many images half sent\x1b\\",
        "the ninth says why it cannot start"
    );
    assert!(images(&graphics).is_empty(), "none of the nine is held");
}
