//! Times the grid-to-rows pass a screen costs, by workload.

use std::{
    fmt::Write as _,
    hint::black_box,
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::VoidListener,
    grid::Dimensions,
    index::{Column, Line},
    term::{Config, Term, test::TermSize},
    vte::ansi::Processor,
};
use terminai::{
    term::{
        frame::{Frame, frame_into},
        ink::Ink,
    },
    themes,
};

const COLUMNS: usize = 300;
const LINES: usize = 80;
const RUNS: usize = 500;

fn screen(bytes: &[u8]) -> (Term<VoidListener>, Ink) {
    let mut term = Term::new(
        Config::default(),
        &TermSize::new(COLUMNS, LINES),
        VoidListener,
    );
    let mut parser: Processor = Processor::new();
    parser.advance(&mut term, bytes);
    let ink = Ink::new(
        themes::find("dracula").expect("dracula"),
        term.colors(),
        1.0,
    );
    (term, ink)
}

/// Prose in the terminal's own colors: a few runs a line, the rest default cells.
fn code() -> String {
    let mut screen = String::new();
    for line in 0..LINES {
        let _ = write!(
            screen,
            "\x1b[0m    let {} = compute(&self.input[{}..]) + {};\r\n",
            ["value", "index", "width", "count"][line % 4],
            line,
            line
        );
    }
    screen
}

/// A tui: indexed colors over every cell, and box drawing on its borders.
fn tui() -> String {
    let mut screen = String::new();
    for line in 0..LINES {
        let (ground, text) = (16 + (line * 7) % 216, 232 + line % 24);
        let _ = write!(screen, "\x1b[48;5;{ground}m\x1b[38;5;{text}m");
        let rule = line == 0 || line == LINES - 1;
        for column in 0..COLUMNS {
            let mark = if rule {
                if column == 0 {
                    '┌'
                } else if column == COLUMNS - 1 {
                    '┐'
                } else {
                    '─'
                }
            } else if column == 0 || column == COLUMNS - 1 {
                '│'
            } else if column == 1 {
                ' '
            } else {
                'x'
            };
            screen.push(mark);
        }
        if line + 1 < LINES {
            screen.push_str("\x1b[0m\r\n");
        }
    }
    screen
}

/// Every cell truecolor, each its own color.
fn truecolor() -> String {
    let mut screen = String::new();
    for line in 0..LINES {
        for column in 0..COLUMNS {
            let (r, g, b) = (column % 256, line * 3 % 256, (column + line) % 256);
            let _ = write!(screen, "\x1b[38;2;{r};{g};{b}m\x1b[48;2;{b};{r};{g}m#");
        }
        if line + 1 < LINES {
            screen.push_str("\x1b[0m\r\n");
        }
    }
    screen
}

/// Wide characters, one cluster a cell pair.
fn wide() -> String {
    let mut screen = String::new();
    for line in 0..LINES {
        for _ in 0..COLUMNS / 2 {
            screen.push('漢');
        }
        if line + 1 < LINES {
            screen.push_str("\r\n");
        }
    }
    screen
}

fn time(term: &Term<VoidListener>, ink: &Ink) -> Duration {
    let mut frame = Frame::default();
    let mut times = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let at = Instant::now();
        frame_into(term, ink, &[], &mut frame);
        times.push(at.elapsed());
        black_box(&frame);
    }
    times.sort_unstable();
    times[0]
}

/// What reading the grid's cells alone costs: the floor a frame's read stands on.
fn floor(term: &Term<VoidListener>) -> Duration {
    let mut times = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let at = Instant::now();
        let mut sum = 0u32;
        for indexed in term.renderable_content().display_iter {
            sum = sum.wrapping_add(indexed.cell.c as u32);
        }
        black_box(sum);
        times.push(at.elapsed());
    }
    times.sort_unstable();
    times[0]
}

/// The walk find does over the whole scrollback at each keystroke: every cell into one string.
fn history(term: &Term<VoidListener>) -> Duration {
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let at = Instant::now();
        let mut text = String::with_capacity(term.columns() * 10000);
        for line in term.topmost_line().0..=term.bottommost_line().0 {
            let row = &term.grid()[Line(line)];
            for column in 0..term.columns() {
                text.push(row[Column(column)].c);
            }
            text.push('\n');
        }
        black_box(text.len());
        best = best.min(at.elapsed());
    }
    best
}

fn main() {
    let mut deep = String::new();
    for line in 0..12000 {
        for column in 0..200 {
            deep.push(char::from(b'a' + ((line + column) % 26) as u8));
        }
        deep.push_str("\r\n");
    }
    let mut term = Term::new(Config::default(), &TermSize::new(200, 24), VoidListener);
    let mut parser: Processor = Processor::new();
    parser.advance(&mut term, deep.as_bytes());
    let walked = history(&term);
    println!(
        "   history: {:>8.1} ms a keystroke over {} lines of {} columns",
        walked.as_secs_f64() * 1e3,
        term.bottommost_line().0 - term.topmost_line().0 + 1,
        term.columns(),
    );
    println!();

    for (name, bytes) in [
        ("code", code()),
        ("tui", tui()),
        ("truecolor", truecolor()),
        ("wide", wide()),
    ] {
        let (term, ink) = screen(bytes.as_bytes());
        let best = time(&term, &ink);
        let bare = floor(&term);
        let cells = COLUMNS * LINES;
        println!(
            "{name:>9}: {:>8.1} µs a frame, {:>6.1} ns a cell, {:>6.1} Mcells/s, cells alone {:.1} µs",
            best.as_secs_f64() * 1e6,
            best.as_secs_f64() * 1e9 / cells as f64,
            cells as f64 / best.as_secs_f64() / 1e6,
            bare.as_secs_f64() * 1e6,
        );
    }
}
