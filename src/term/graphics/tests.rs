use super::*;
use base64::Engine;

/// A two-by-two red image, RGBA: four pixels `BGRX`.
fn rgba() -> Vec<u8> {
    vec![
        0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255,
    ]
}

/// A real PNG, one pixel, as `f=100` carries its own size.
const PNG: [u8; 77] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
    0x02, 0, 0, 0, 0x02, 0x08, 0x02, 0, 0, 0, 0xfd, 0xd4, 0x9a, 0x73, 0, 0, 0, 0x14, 0x49, 0x44,
    0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xc0, 0, 0xc2, 0x0c, 0xff, 0xff, 0xff, 0x67, 0,
    0, 0x1e, 0xef, 0x04, 0xfc, 0xa3, 0xc8, 0xb4, 0xf7, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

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
fn apply(
    graphics: &mut Graphics,
    command: Option<Command>,
    foreground: i32,
    caret: (i32, usize),
) -> Option<Vec<u8>> {
    graphics.apply(command, foreground, caret)
}

/// The body the scanner hands `read`, after `ESC _ G` opens the APC; `G` is still in it.
fn graphics_reply(body: &str) -> String {
    reply_to(body).expect("it answers")
}

/// What the terminal answers `body` with; none when it says nothing.
fn reply_to(body: &str) -> Option<String> {
    let said = apply(&mut Graphics::default(), read(body.as_bytes()), 0, (0, 0))?;
    Some(String::from_utf8(said).expect("utf-8"))
}

/// Every image it holds; the tests read the one they built.
fn images(graphics: &Graphics) -> Vec<&Shown> {
    graphics.shown().collect()
}

/// A placement as the tests read it: image, number, line, column and the cells it named.
type At = (u32, Option<u32>, i32, usize, Option<(u16, u16)>);

/// Where it placed images itself.
fn placed(graphics: &Graphics) -> Vec<At> {
    graphics
        .placed()
        .map(|(placement, _)| {
            (
                placement.image,
                placement.number,
                placement.line,
                placement.column,
                placement.cells,
            )
        })
        .collect()
}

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
fn a_virtual_placement_spans_cells_and_stays_unanchored() {
    let mut graphics = Graphics::default();
    let rgb = STANDARD.encode([7u8; 2 * 3 * 3]);
    apply(
        &mut graphics,
        read(format!("a=T,C=1,U=1,f=24,s=2,v=2,r=3,c=4;{rgb}").as_bytes()),
        5,
        (8, 8),
    );
    assert_eq!(images(&graphics).len(), 1);
    assert!(
        placed(&graphics).is_empty(),
        "a virtual placement waits for the grid's own placeholders, so the terminal places nothing"
    );
}

#[test]
fn a_plain_transmit_keeps_no_span() {
    let mut graphics = Graphics::default();
    let rgb = STANDARD.encode([7u8; 2 * 3 * 3]);
    apply(
        &mut graphics,
        read(format!("a=T,f=24,s=2,v=2;{rgb}").as_bytes()),
        5,
        (8, 8),
    );
    assert_eq!(
        placed(&graphics),
        vec![(images(&graphics)[0].id, None, 8, 8, None)],
        "no `U=1`, so it stands at the cursor over one cell"
    );
}

/// yazi sends its placement over chunks: `U=1` rides the first, the rest are bare `m=` blocks.
/// The span must live through them, or the image anchors at the cursor instead of waiting.
#[test]
fn a_span_survives_its_continuation_chunks() {
    let mut graphics = Graphics::default();
    let pixels = (0..12).flat_map(|_| [0u8, 0, 255, 255]).collect::<Vec<_>>();
    let first = STANDARD.encode(&pixels[..24]);
    let last = STANDARD.encode(&pixels[24..]);
    apply(
        &mut graphics,
        read(format!("a=T,C=1,U=1,f=32,s=3,v=4,m=1;{first}").as_bytes()),
        5,
        (9, 9),
    );
    apply(
        &mut graphics,
        read(format!("m=0;{last}").as_bytes()),
        5,
        (9, 9),
    );
    assert_eq!(images(&graphics).len(), 1);
    assert!(
        placed(&graphics).is_empty(),
        "yazi names no r= or c=; its placeholders say where it stands"
    );
}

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
    // yazi sends `q=2` on its first chunk and nothing but `m=` on the rest; answering the last
    // one put an OK in its keys, which yazi read as the letters that run its shell command.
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

/// Sends one sequence to `graphics`, as a program would.
fn send(graphics: &mut Graphics, body: &str) -> Option<Vec<u8>> {
    graphics.apply(read(body.as_bytes()), 0, (0, 0))
}

#[test]
fn a_delete_takes_what_its_letter_names() {
    let mut graphics = Graphics::default();
    let png = STANDARD.encode(PNG);
    send(&mut graphics, &format!("i=1,a=t,f=100;{png}"));
    send(&mut graphics, &format!("i=2,a=t,f=100;{png}"));
    assert_eq!(images(&graphics).len(), 2);
    // A lowercase letter takes placements alone, which are the program's own cells to erase.
    send(&mut graphics, "a=d,d=i,i=1");
    assert_eq!(images(&graphics).len(), 2, "d=i keeps the image itself");
    send(&mut graphics, "a=d,d=a");
    assert_eq!(images(&graphics).len(), 2, "d=a keeps every image");
    // An uppercase one takes the image with them.
    send(&mut graphics, "a=d,d=I,i=1");
    assert_eq!(images(&graphics).len(), 1);
    // `d=A` is what yazi sends when it leaves a file: every image goes.
    send(&mut graphics, "a=d,d=A");
    assert!(images(&graphics).is_empty(), "d=A clears every image");
    assert_eq!(graphics.count(), 0);
}

#[test]
fn a_delete_it_does_not_do_is_refused_rather_than_ignored() {
    for letter in ["x", "y", "z", "f", "n"] {
        assert!(
            matches!(
                read(format!("a=d,d={letter}").as_bytes()),
                Some(Command::Refuse { .. })
            ),
            "a delete by {letter} names placements or frames this terminal keeps no record of"
        );
    }
    assert!(
        matches!(read(b"a=d,d=I"), Some(Command::Refuse { .. })),
        "an image delete names no image"
    );
}

/// Two images at two cells, to take one away from.
fn two_placed(graphics: &mut Graphics) {
    let png = STANDARD.encode(PNG);
    graphics.apply(
        read(format!("i=1,a=T,f=100,p=11;{png}").as_bytes()),
        0,
        (3, 5),
    );
    graphics.apply(
        read(format!("i=2,a=T,f=100,p=22;{png}").as_bytes()),
        0,
        (9, 20),
    );
}

#[test]
fn a_delete_by_cell_takes_the_placement_that_covers_it() {
    let mut graphics = Graphics::default();
    two_placed(&mut graphics);
    assert_eq!(placed(&graphics).len(), 2);
    graphics.apply(read(b"a=d,d=c"), 0, (9, 20));
    let left = placed(&graphics);
    assert_eq!(left.len(), 1, "only the placement under the cursor goes");
    assert_eq!(left[0].0, 1, "and it is the other one");
    assert_eq!(
        images(&graphics).len(),
        2,
        "a lowercase delete keeps both images"
    );
}

#[test]
fn a_delete_by_number_takes_one_placement() {
    let mut graphics = Graphics::default();
    two_placed(&mut graphics);
    graphics.apply(read(b"a=d,d=p,p=11"), 0, (0, 0));
    let left = placed(&graphics);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].1, Some(22), "the numbered one went");
    graphics.apply(read(b"a=d,d=P,p=22"), 0, (0, 0));
    assert!(placed(&graphics).is_empty());
    let held = images(&graphics);
    assert_eq!(held.len(), 1, "the image of placement 22 went with it");
    assert_eq!(held[0].id, 1, "and image 1 stays, its placement gone");
}

#[test]
fn a_delete_by_number_of_an_image_takes_only_that_image() {
    let mut graphics = Graphics::default();
    two_placed(&mut graphics);
    // `q` names the placement of one image; `p` the placement alone.
    graphics.apply(read(b"a=d,d=q,p=11,i=2"), 0, (0, 0));
    assert_eq!(
        placed(&graphics).len(),
        2,
        "image 2 has no placement 11, so nothing goes"
    );
    graphics.apply(read(b"a=d,d=q,p=11,i=1"), 0, (0, 0));
    assert_eq!(placed(&graphics).len(), 1);
    assert!(
        matches!(read(b"a=d,d=q,p=11"), Some(Command::Refuse { .. })),
        "a `q` that names no image names no placement it could take"
    );
}

#[test]
fn a_delete_of_every_placement_keeps_the_images_a_lowercase_letter_names() {
    let mut graphics = Graphics::default();
    two_placed(&mut graphics);
    graphics.apply(read(b"a=d,d=a"), 0, (0, 0));
    assert!(placed(&graphics).is_empty(), "every placement goes");
    assert_eq!(images(&graphics).len(), 2, "and neither image does");
}

#[test]
fn dropping_an_image_drops_where_it_stood() {
    let mut graphics = Graphics::default();
    two_placed(&mut graphics);
    graphics.apply(read(b"a=d,d=I,i=1"), 0, (0, 0));
    let left = placed(&graphics);
    assert_eq!(left.len(), 1, "the placement of image 1 went with it");
    assert_eq!(left[0].0, 2);
}

#[test]
fn a_transmission_replaces_the_image_its_id_already_names() {
    let mut graphics = Graphics::default();
    let small = STANDARD.encode(vec![0u8; 2 * 2 * 4]);
    apply(
        &mut graphics,
        read(format!("i=9,a=t,f=32,s=2,v=2;{small}").as_bytes()),
        0,
        (0, 0),
    );
    let png = STANDARD.encode(PNG);
    apply(
        &mut graphics,
        read(format!("i=9,a=t,f=100;{png}").as_bytes()),
        0,
        (0, 0),
    );
    let held = images(&graphics);
    assert_eq!(held.len(), 1, "one image holds id 9, as kitty says");
    let size = held[0].image.size(0);
    assert_eq!(
        (size.width.0, size.height.0),
        (2, 2),
        "the new transmission is the one it holds"
    );
}

#[test]
fn an_image_lost_to_the_delete_carries_no_pixels_into_the_next() {
    let mut graphics = Graphics::default();
    let png = STANDARD.encode(PNG);
    apply(
        &mut graphics,
        read(format!("i=3,a=t,f=100;{png}").as_bytes()),
        0,
        (0, 0),
    );
    apply(&mut graphics, read(b"a=d,d=I,i=3"), 0, (0, 0));
    assert!(images(&graphics).is_empty());
    assert_eq!(
        graphics.count(),
        0,
        "and nothing of it stays for the log to count"
    );
}
