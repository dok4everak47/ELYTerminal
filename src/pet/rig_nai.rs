//! The nai, the round yellow critter the owner drew: its parts as they were drawn, framed and boned.

use super::look::{Mark, Mouth};
use super::rig::{Bone, Part};

/// Its head's box in its drawing's units; the edge it holds runs at y 712.
pub(super) const VIEW: [f32; 4] = [165.0, 120.0, 919.0, 592.0];
/// The point its head turns and grows about.
pub(super) const HEAD_PIVOT: (f32, f32) = (625.0, 660.0);

/// A part with no pivot of its own.
#[rustfmt::skip]
const fn part(name: &'static str, color: u32, frame: [f32; 4], bone: Bone, shapes: &'static str) -> Part {
    Part { name, color, alpha: 1.0, frame, pivot: (624.0, 465.0), bone, shapes }
}

/// Every layer, back to front. Each frame is its drawing's bounding box; the paths are the drawing's own. The marks are Ely's own marks, scaled twice and a fifth into place.
#[rustfmt::skip]
pub(super) const PARTS: &[Part] = &[

    // The body's fill, which covers the gap its hop opens between its bottom and the edge.
    part("body-fill", 0xFFD32D, [170.0, 570.0, 908.0, 330.0], Bone::Body, r#"<path d="M170 570H1078V900H170Z"/>"#),
    part("body-back", 0xF7C52A, [164.0, 514.0, 919.0, 199.0], Bone::Body, r#"<path d="M165 712C163 651 184 600 226 561C271 519 325 505 384 521C435 538 469 585 485 648L539 712ZM765 712C781 585 815 538 866 521C925 505 979 519 1021 561C1063 600 1084 651 1082 712Z"/>"#),
    part("belly", 0xFFF7E4, [408.0, 622.0, 439.0, 91.0], Bone::Body, r#"<path d="M409 712C450 662 506 636 566 628C608 622 647 622 689 628C749 636 805 662 846 712Z"/>"#),
    part("arm-l", 0xFFD02D, [164.0, 516.0, 279.0, 197.0], Bone::Body, r#"<path d="M165 712C164 654 184 600 226 561C263 527 307 510 350 519C389 527 421 560 437 600C450 632 438 675 418 712Z"/>"#),
    part("arm-r", 0xFFD02D, [806.0, 516.0, 279.0, 197.0], Bone::Body, r#"<path d="M1084 712C1085 654 1065 600 1023 561C986 527 942 510 899 519C860 527 828 560 812 600C799 632 811 675 831 712Z"/>"#),
    part("head", 0xFFD32D, [304.0, 218.0, 642.0, 515.0], Bone::Head, r#"<path d="M625 219C535 219 455 247 397 302C337 360 305 437 305 526C305 592 324 644 359 677C400 715 473 732 625 732C777 732 850 715 891 677C926 644 945 592 945 526C945 437 913 360 853 302C795 247 715 219 625 219Z"/>"#),
    part("tone-l", 0xFFCE27, [304.0, 301.0, 111.0, 365.0], Bone::Head, r#"<path d="M305 526C305 438 337 360 397 302C367 366 350 431 350 501C350 570 372 621 414 665C350 645 305 598 305 526Z"/>"#),
    part("tone-r", 0xFFCE27, [835.0, 301.0, 111.0, 365.0], Bone::Head, r#"<path d="M945 526C945 438 913 360 853 302C883 366 900 431 900 501C900 570 878 621 836 665C900 645 945 598 945 526Z"/>"#),
    Part { name: "blush", color: 0xF4A13B, alpha: 0.75, frame: [345.0, 437.0, 558.0, 102.0], pivot: (624.0, 488.0), bone: Bone::Blush, shapes: r#"<circle cx="392" cy="492" r="46"/><circle cx="856" cy="484" r="46"/>"# },
    Part { name: "iris-l", color: 0x211E1D, alpha: 1.0, frame: [399.0, 287.0, 106.0, 130.0], pivot: (452.0, 352.0), bone: Bone::Iris(0), shapes: r#"<ellipse cx="452" cy="352" rx="52" ry="64"/>"# },
    Part { name: "shine-l", color: 0xFFFFFF, alpha: 1.0, frame: [414.0, 310.0, 66.0, 84.0], pivot: (452.0, 352.0), bone: Bone::Iris(0), shapes: r#"<circle cx="434" cy="330" r="19"/><circle cx="470" cy="384" r="9"/>"# },
    Part { name: "iris-r", color: 0x211E1D, alpha: 1.0, frame: [727.0, 257.0, 106.0, 130.0], pivot: (780.0, 322.0), bone: Bone::Iris(1), shapes: r#"<ellipse cx="780" cy="322" rx="52" ry="64"/>"# },
    Part { name: "shine-r", color: 0xFFFFFF, alpha: 1.0, frame: [742.0, 280.0, 66.0, 84.0], pivot: (780.0, 322.0), bone: Bone::Iris(1), shapes: r#"<circle cx="762" cy="300" r="19"/><circle cx="798" cy="354" r="9"/>"# },
    Part { name: "lid-l", color: 0xFFD32D, alpha: 1.0, frame: [397.0, 285.0, 112.0, 68.0], pivot: (452.0, 352.0), bone: Bone::Lid(0), shapes: r#"<path d="M398 352C402 300 424 286 452 286C482 286 504 302 508 344C500 312 480 304 452 304C424 304 406 320 398 352Z"/>"# },
    Part { name: "lid-r", color: 0xFFD32D, alpha: 1.0, frame: [725.0, 255.0, 112.0, 68.0], pivot: (780.0, 322.0), bone: Bone::Lid(1), shapes: r#"<path d="M726 322C730 270 752 256 780 256C810 256 832 272 836 314C828 282 808 274 780 274C752 274 734 290 726 322Z"/>"# },
    Part { name: "arc-l", color: 0x211E1D, alpha: 1.0, frame: [385.0, 326.0, 136.0, 70.0], pivot: (452.0, 352.0), bone: Bone::Arc(0), shapes: r#"<path d="M386 395C394 359 422 335 454 329C480 324 504 332 520 354C492 342 466 344 443 353C420 362 402 380 386 395Z"/>"# },
    Part { name: "arc-r", color: 0x211E1D, alpha: 1.0, frame: [704.0, 296.0, 146.0, 65.0], pivot: (780.0, 322.0), bone: Bone::Arc(1), shapes: r#"<path d="M705 338C723 307 753 297 781 300C813 304 837 326 849 360C826 337 801 323 775 320C747 317 724 325 705 338Z"/>"# },
    Part { name: "lines", color: 0x211E1D, alpha: 1.0, frame: [391.0, 313.0, 450.0, 48.0], pivot: (624.0, 352.0), bone: Bone::Lines, shapes: r#"<path fill="none" stroke="black" stroke-width="14" stroke-linecap="round" d="M400 352H504M728 322H832"/>"# },
    Part { name: "mouth-smile", color: 0x211E1D, alpha: 1.0, frame: [531.0, 453.0, 182.0, 62.0], pivot: (620.0, 466.0), bone: Bone::Mouth(Mouth::Smile), shapes: r#"<path fill="none" stroke="black" stroke-width="16" stroke-linecap="round" stroke-linejoin="round" d="M540 462Q580 506 622 466Q664 506 704 462"/>"# },
    Part { name: "mouth-grin", color: 0x211C1D, alpha: 1.0, frame: [486.0, 369.0, 268.0, 188.0], pivot: (620.0, 465.0), bone: Bone::Mouth(Mouth::Grin), shapes: r#"<defs><clipPath id="gm"><path d="M505 385C548 369 701 369 735 389C754 400 753 441 739 477C719 524 674 550 625 556C576 550 531 524 511 477C496 441 486 401 505 385Z"/></clipPath></defs><path d="M505 385C548 369 701 369 735 389C754 400 753 441 739 477C719 524 674 550 625 556C576 550 531 524 511 477C496 441 486 401 505 385Z"/>"# },
    Part { name: "mouth-grin-teeth", color: 0xFFFFFF, alpha: 1.0, frame: [486.0, 369.0, 268.0, 188.0], pivot: (620.0, 465.0), bone: Bone::Mouth(Mouth::Grin), shapes: r#"<defs><clipPath id="gm"><path d="M505 385C548 369 701 369 735 389C754 400 753 441 739 477C719 524 674 550 625 556C576 550 531 524 511 477C496 441 486 401 505 385Z"/></clipPath></defs><g clip-path="url(#gm)"><path d="M506 389C520 378 540 378 553 388C555 405 565 415 579 415C594 415 603 405 612 389C625 403 635 412 650 412C666 412 676 402 685 385C704 379 722 383 735 394C733 414 726 427 713 431C697 437 681 427 672 415C659 429 641 433 625 418C609 435 590 432 577 417C565 432 546 438 530 427C516 418 510 405 506 389Z"/></g>"# },
    Part { name: "mouth-grin-tongue", color: 0xE96570, alpha: 1.0, frame: [486.0, 369.0, 268.0, 188.0], pivot: (620.0, 465.0), bone: Bone::Mouth(Mouth::Grin), shapes: r#"<defs><clipPath id="gm"><path d="M505 385C548 369 701 369 735 389C754 400 753 441 739 477C719 524 674 550 625 556C576 550 531 524 511 477C496 441 486 401 505 385Z"/></clipPath></defs><g clip-path="url(#gm)"><path d="M525 530C548 505 582 488 625 486C668 488 702 505 725 530C699 546 664 555 625 556C586 555 551 546 525 530Z"/></g>"# },
    Part { name: "mouth-gasp", color: 0x211C1D, alpha: 1.0, frame: [589.0, 431.0, 62.0, 77.0], pivot: (620.0, 470.0), bone: Bone::Mouth(Mouth::Gasp), shapes: r#"<ellipse cx="620" cy="470" rx="30" ry="38"/>"# },
    Part { name: "mouth-flat", color: 0x211E1D, alpha: 1.0, frame: [543.0, 457.0, 158.0, 18.0], pivot: (620.0, 466.0), bone: Bone::Mouth(Mouth::Flat), shapes: r#"<path fill="none" stroke="black" stroke-width="14" stroke-linecap="round" d="M552 466H692"/>"# },
    Part { name: "mouth-frown", color: 0x211E1D, alpha: 1.0, frame: [527.0, 429.0, 188.0, 80.0], pivot: (620.0, 466.0), bone: Bone::Mouth(Mouth::Frown), shapes: r#"<path fill="none" stroke="black" stroke-width="14" stroke-linecap="round" d="M536 500Q620 436 706 498"/>"# },
    Part { name: "brows", color: 0x211E1D, alpha: 1.0, frame: [373.0, 229.0, 504.0, 72.0], pivot: (624.0, 300.0), bone: Bone::Brows, shapes: r#"<g fill="none" stroke="black" stroke-width="16" stroke-linecap="round"><path d="M382 292L520 268"/><path d="M868 262L730 238"/></g>"# },
    Part { name: "ahoge", color: 0xFFD32D, alpha: 1.0, frame: [584.0, 104.0, 102.0, 122.0], pivot: (625.0, 222.0), bone: Bone::Ahoge, shapes: r#"<path d="M600 224C585 165 615 105 685 110C635 130 622 165 632 222Z"/>"# },
    part("armfront-l", 0xFFD02D, [164.0, 550.0, 267.0, 163.0], Bone::Body, r#"<path d="M165 712C164 665 179 624 207 594C239 560 277 546 316 553C357 560 389 592 410 628C425 654 429 686 418 712Z"/>"#),
    part("armfront-r", 0xFFD02D, [823.0, 550.0, 267.0, 163.0], Bone::Body, r#"<path d="M1084 712C1085 665 1070 624 1042 594C1010 560 972 546 933 553C892 560 860 592 839 628C824 654 820 686 831 712Z"/>"#),
    part("hand-l", 0x252525, [256.0, 679.0, 123.0, 86.0], Bone::Hand(0), r#"<path d="M257 718C257 704 265 696 278 696C291 696 299 706 300 720L301 742C301 755 293 763 281 764C268 764 260 754 259 741ZM299 709C299 696 307 688 320 688C333 688 341 699 342 713L343 736C343 749 335 757 323 758C310 758 302 748 301 735ZM338 700C338 687 346 680 358 680C371 680 378 691 378 705L378 727C377 740 369 747 357 747C345 746 338 737 338 724Z"/>"#),
    part("hand-r", 0x252525, [871.0, 679.0, 123.0, 86.0], Bone::Hand(1), r#"<path d="M993 718C993 704 985 696 972 696C959 696 951 706 950 720L949 742C949 755 957 763 969 764C982 764 990 754 991 741ZM951 709C951 696 943 688 930 688C917 688 909 699 908 713L907 736C907 749 915 757 927 758C940 758 948 748 949 735ZM912 700C912 687 904 680 892 680C879 680 872 691 872 705L872 727C873 740 881 747 893 747C905 746 912 737 912 724Z"/>"#),
    Part { name: "bang", color: 0xFFB020, alpha: 1.0, frame: [920.0, 140.0, 44.0, 165.0], pivot: (942.0, 270.0), bone: Bone::Mark(Mark::Bang), shapes: "<g transform=\"translate(110.4 63) scale(2.2)\"><path d=\"M371 38L385 38L380 86L376 86Z\"/><circle cx=\"378\" cy=\"100\" r=\"7\"/><g fill=\"none\" stroke=\"black\" stroke-width=\"3\"><path d=\"M371 38L385 38L380 86L376 86Z\"/><circle cx=\"378\" cy=\"100\" r=\"7\"/></g></g>" },
    Part { name: "z1", color: 0x9FA3D9, alpha: 1.0, frame: [860.0, 230.0, 62.0, 66.0], pivot: (891.0, 263.0), bone: Bone::Mark(Mark::Z1), shapes: "<g transform=\"translate(94.4 84.8) scale(2.2)\"><path fill=\"none\" stroke=\"black\" stroke-width=\"5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M352 70H372L352 92H372\"/></g>" },
    Part { name: "z2", color: 0x9FA3D9, alpha: 1.0, frame: [985.0, 150.0, 48.0, 53.0], pivot: (1009.0, 176.0), bone: Bone::Mark(Mark::Z2), shapes: "<g transform=\"translate(157.8 75.2) scale(2.2)\"><path fill=\"none\" stroke=\"black\" stroke-width=\"5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M380 38H394L380 54H394\"/></g>" },
    Part { name: "heart", color: 0xFF5C93, alpha: 1.0, frame: [850.0, 330.0, 128.0, 101.0], pivot: (914.0, 380.0), bone: Bone::Mark(Mark::Heart), shapes: "<g transform=\"translate(82.2 209) scale(2.2)\"><path d=\"M378 70C366 56 350 66 356 80C360 90 378 100 378 100C378 100 396 90 400 80C406 66 390 56 378 70Z\"/></g>" },
    Part { name: "sparkle-l", color: 0xFFE48A, alpha: 1.0, frame: [180.0, 290.0, 75.0, 75.0], pivot: (217.0, 327.0), bone: Bone::Mark(Mark::SparkleLeft), shapes: "<g transform=\"translate(-90.6 138.2) scale(2.2)\"><path d=\"M140 70Q143 84 156 86Q143 88 140 102Q137 88 124 86Q137 84 140 70Z\"/></g>" },
    Part { name: "sparkle-r", color: 0xFFE48A, alpha: 1.0, frame: [950.0, 290.0, 57.0, 57.0], pivot: (978.0, 318.0), bone: Bone::Mark(Mark::SparkleRight), shapes: "<g transform=\"translate(142.6 177.8) scale(2.2)\"><path d=\"M380 52Q382 62 392 64Q382 66 380 76Q378 66 368 64Q378 62 380 52Z\"/></g>" },
    Part { name: "drop", color: 0x9CD5FF, alpha: 1.0, frame: [960.0, 420.0, 48.0, 71.0], pivot: (984.0, 455.0), bone: Bone::Mark(Mark::Drop), shapes: "<g transform=\"translate(220.8 142.8) scale(2.2)\"><path d=\"M346 128Q356 144 350 152Q340 156 338 146Q338 138 346 128Z\"/></g>" },
    Part { name: "drop-edge", color: 0x5AA0D8, alpha: 1.0, frame: [960.0, 420.0, 48.0, 71.0], pivot: (984.0, 455.0), bone: Bone::Mark(Mark::Drop), shapes: "<g transform=\"translate(220.8 142.8) scale(2.2)\"><path fill=\"none\" stroke=\"black\" stroke-width=\"2\" d=\"M346 128Q356 144 350 152Q340 156 338 146Q338 138 346 128Z\"/></g>" },
];
