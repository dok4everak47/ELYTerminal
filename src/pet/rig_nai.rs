//! The nai, the round yellow critter the owner drew: its parts as they were drawn, framed and boned.

use super::look::Mouth;
use super::rig::{Bone, Part};

/// Its head's box in its drawing's units; the edge it holds runs at y 585.
pub(super) const VIEW: [f32; 4] = [162.0, 120.0, 730.0, 465.0];
/// The point its head turns and grows about.
pub(super) const HEAD_PIVOT: (f32, f32) = (512.0, 640.0);

/// A part with no pivot of its own.
#[rustfmt::skip]
const fn part(name: &'static str, color: u32, frame: [f32; 4], bone: Bone, shapes: &'static str) -> Part {
    Part { name, color, alpha: 1.0, frame, pivot: (512.0, 450.0), bone, shapes }
}

/// The grin's clip, which each of its three parts carries, since each paints as its own document.
macro_rules! grin {
    ($shapes:literal) => {
        concat!(
            r#"<defs><clipPath id="gm"><path d="M405 378C450 356 570 356 619 378C641 388 627 460 603 488C581 515 547 542 512 550C477 542 443 515 421 488C397 460 383 388 405 378Z"/></clipPath></defs>"#,
            $shapes
        )
    };
}

/// Every layer, back to front. Each frame is its drawing's bounding box; the paths are the drawing's own.
#[rustfmt::skip]
pub(super) const PARTS: &[Part] = &[
    part("body", 0xF8C629, [165.0, 487.0, 723.0, 225.0], Bone::Body, r#"<path d="M170 710C160 660 175 585 225 535C265 493 340 475 415 505L610 505C690 475 770 490 825 535C875 580 890 660 885 710Z"/>"#),
    part("shoulder-l", 0xFFD02D, [167.0, 499.0, 246.0, 213.0], Bone::Body, r#"<path d="M170 710C165 645 183 580 235 535C276 500 328 490 370 515C416 550 425 625 390 710Z"/>"#),
    part("shoulder-r", 0xFFD02D, [611.0, 499.0, 246.0, 213.0], Bone::Body, r#"<path d="M854 710C859 645 841 580 789 535C748 500 696 490 654 515C608 550 599 625 634 710Z"/>"#),
    part("belly", 0xFFF6DF, [323.0, 514.0, 378.0, 203.0], Bone::Body, r#"<path d="M325 715C340 610 410 525 512 516C614 525 684 610 699 715Z"/>"#),
    part("head", 0xFFD32E, [254.0, 178.0, 516.0, 509.0], Bone::Head, r#"<path d="M512 180C370 180 270 275 258 415C248 510 280 585 325 630C365 667 435 684 512 685C589 684 659 667 699 630C744 585 776 510 766 415C754 275 654 180 512 180Z"/>"#),
    part("face-l", 0xFFCE27, [256.0, 228.0, 126.0, 364.0], Bone::Head, r#"<path d="M258 420C260 340 300 275 365 230C325 300 310 380 320 465C327 520 348 560 380 590C320 570 270 510 258 420Z"/>"#),
    part("face-r", 0xFFCE27, [642.0, 228.0, 126.0, 364.0], Bone::Head, r#"<path d="M766 420C764 340 724 275 659 230C699 300 714 380 704 465C697 520 676 560 644 590C704 570 754 510 766 420Z"/>"#),
    Part { name: "arc-l", color: 0x201D1C, alpha: 1.0, frame: [318.0, 268.0, 142.0, 64.0], pivot: (390.0, 300.0), bone: Bone::Arc(0), shapes: r#"<path d="M320 323C350 263 421 256 458 290C425 274 371 280 325 326Q318 334 320 323Z"/>"# },
    Part { name: "arc-r", color: 0x201D1C, alpha: 1.0, frame: [575.0, 257.0, 138.0, 59.0], pivot: (640.0, 290.0), bone: Bone::Arc(1), shapes: r#"<path d="M577 282C615 244 687 252 710 309Q712 318 706 311C666 270 617 263 577 282Z"/>"# },
    Part { name: "mouth", color: 0x211C1E, alpha: 1.0, frame: [392.0, 360.0, 240.0, 192.0], pivot: (512.0, 450.0), bone: Bone::Mouth(Mouth::Grin), shapes: grin!(r#"<path d="M405 378C450 356 570 356 619 378C641 388 627 460 603 488C581 515 547 542 512 550C477 542 443 515 421 488C397 460 383 388 405 378Z"/>"#) },
    Part { name: "teeth", color: 0xFFFFFF, alpha: 1.0, frame: [412.0, 375.0, 200.0, 56.0], pivot: (512.0, 450.0), bone: Bone::Mouth(Mouth::Grin), shapes: grin!(r#"<g clip-path="url(#gm)"><path d="M414 383Q434 371 453 383Q466 407 484 407Q500 407 512 390Q526 407 544 407Q561 407 572 383Q594 371 610 383Q606 417 584 425Q568 436 550 418Q531 434 512 415Q493 434 474 418Q455 436 439 425Q418 416 414 383Z"/></g>"#) },
    Part { name: "tongue", color: 0xEC6570, alpha: 1.0, frame: [430.0, 484.0, 164.0, 64.0], pivot: (512.0, 450.0), bone: Bone::Mouth(Mouth::Grin), shapes: grin!(r#"<g clip-path="url(#gm)"><path d="M432 516C451 497 480 486 512 486C544 486 573 497 592 516C572 535 545 546 512 546C479 546 452 535 432 516Z"/></g>"#) },
    part("arm-l", 0xFFCE2C, [164.0, 492.0, 259.0, 222.0], Bone::Body, r#"<path d="M168 710C163 659 168 612 190 572C211 533 255 493 298 494C341 497 374 532 391 577L421 626L370 712Z"/>"#),
    part("arm-r", 0xFFCE2C, [601.0, 492.0, 259.0, 222.0], Bone::Body, r#"<path d="M856 710C861 659 856 612 834 572C813 533 769 493 726 494C683 497 650 532 633 577L603 626L654 712Z"/>"#),
    part("hand-l", 0x252525, [210.0, 554.0, 117.0, 83.0], Bone::Hand(0), r#"<path d="M214 592C213 577 220 567 233 567C246 568 250 579 250 593L251 613C250 627 241 636 229 635C216 634 212 623 212 610ZM250 584C250 570 258 562 271 562C284 563 289 574 289 589L289 612C288 626 279 633 267 631C254 629 250 619 250 605ZM287 577C288 563 296 555 308 556C320 557 326 568 325 583L323 607C321 620 312 626 301 624C289 622 285 612 286 598Z"/>"#),
    part("hand-r", 0x252525, [697.0, 554.0, 117.0, 83.0], Bone::Hand(1), r#"<path d="M810 592C811 577 804 567 791 567C778 568 774 579 774 593L773 613C774 627 783 636 795 635C808 634 812 623 812 610ZM774 584C774 570 766 562 753 562C740 563 735 574 735 589L735 612C736 626 745 633 757 631C770 629 774 619 774 605ZM737 577C736 563 728 555 716 556C704 557 698 568 699 583L701 607C703 620 712 626 723 624C735 622 739 612 738 598Z"/>"#),
];
