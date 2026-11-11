//! What a delete takes, and what an image costs when it is replaced or drops.

use super::*;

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
