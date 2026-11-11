//! Where a virtual placement stands, and the span it keeps over its chunks.

use super::*;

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

/// yazi sends `U=1` first and bare `m=` blocks after: the span must live through them.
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
