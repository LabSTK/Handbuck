//! Times the document model and the renderer on documents given as files, for `benchmarks/run.mjs`.
//!
//!   cargo run --release -p handbuck-core --example measure -- NAME=FILE [NAME=FILE …]
//!
//! For each document it prints one line of JSON for each measure, with every run in
//! milliseconds. It is a program of its own and no part of the core: the core reads no file
//! and no clock. Nothing of it is in the app or in the page.

use std::time::Instant;

use handbuck_core::document::{
    Author, BlockKey, Document, NewKeys, Operation, OperationInUnits, Replacement, compare, hold,
    parse, units_in,
};
use handbuck_core::profile::{Settings, render};

/// How often each measure is taken. One more run is made first and left out.
const RUNS: usize = 50;
/// How many top-level blocks a first screenful is taken to be.
const SCREENFUL: usize = 40;

struct Counted(u64);

impl NewKeys for Counted {
    fn new_key(&mut self) -> BlockKey {
        self.0 += 1;
        BlockKey(self.0)
    }
}

fn milliseconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn report(measure: &str, name: &str, runs: &[f64]) {
    let runs: Vec<String> = runs.iter().map(|run| format!("{run:.3}")).collect();
    println!(
        r#"{{"measure":"core.{measure}.{name}","runs":[{}]}}"#,
        runs.join(",")
    );
}

fn measure(name: &str, bytes: Vec<u8>) {
    let mut document = Document::from_bytes(bytes).expect("the file is a document");
    let mut keys = Counted(0);

    // Parsing the whole document.
    let mut parsing = Vec::with_capacity(RUNS);
    for run in 0..=RUNS {
        let started = Instant::now();
        let parsed = parse(document.text());
        let took = milliseconds(started);
        assert!(!parsed.blocks.is_empty());
        if run > 0 {
            parsing.push(took);
        }
    }
    report("parse", name, &parsing);

    // The first screenful as HTML: the pieces of the first blocks, from a document that is
    // parsed already. Then one block in the middle, as after a change to it.
    let parsed = parse(document.text());
    let settings = Settings::default();
    let screenful = 0..parsed.blocks.len().min(SCREENFUL);
    let middle_block = parsed.blocks.len() / 2;
    let (mut first_screens, mut blocks) = (Vec::with_capacity(RUNS), Vec::with_capacity(RUNS));
    for run in 0..=RUNS {
        let started = Instant::now();
        let pieces = render(document.text(), &parsed, &settings, screenful.clone());
        let first_screen = milliseconds(started);
        assert!(!pieces.is_empty());
        let started = Instant::now();
        let pieces = render(
            document.text(),
            &parsed,
            &settings,
            middle_block..middle_block + 1,
        );
        let block = milliseconds(started);
        assert!(!pieces.is_empty());
        if run > 0 {
            first_screens.push(first_screen);
            blocks.push(block);
        }
    }
    report("render-first-screen", name, &first_screens);
    report("render-one-block", name, &blocks);

    // One keystroke in the middle of the document, with its position in bytes: the operation,
    // then parsing the whole document again and comparing the new list of blocks with the old
    // one.
    let mut held = hold(&parse(document.text()), &mut keys);
    let middle = {
        let text = document.text();
        let mut at = text.len() / 2;
        while !text.is_char_boundary(at) {
            at += 1;
        }
        at
    };
    let (mut operations, mut edits) = (Vec::with_capacity(RUNS), Vec::with_capacity(RUNS));
    for run in 0..=RUNS {
        let started = Instant::now();
        document
            .apply(&Operation {
                replacement: Replacement {
                    range: middle..middle,
                    text: "x".to_string(),
                },
                author: Author::You,
                revision: document.revision(),
            })
            .expect("a keystroke applies");
        let operation = milliseconds(started);
        let parsed = parse(document.text());
        let (comparison, now_held) = compare(&held, &parsed, &mut keys);
        let took = milliseconds(started);
        assert!(comparison.removed.is_empty());
        held = now_held;
        if run > 0 {
            operations.push(operation);
            edits.push(took);
        }
    }
    report("edit", name, &edits);
    // The operation alone is too short to be held to a record. It is said, for a person.
    operations.sort_by(f64::total_cmp);
    eprintln!(
        "core.operation.{name}: the operation alone took {:.3} ms (median of {RUNS})",
        operations[RUNS / 2]
    );

    // The same keystroke as the page sends it: across the `Bridge`, with its position in
    // UTF-16 code units, each one letter further on than the one before, as typing is.
    let first = units_in(&document.text()[..middle]) as u64;
    let (mut operations, mut keystrokes) = (Vec::with_capacity(RUNS), Vec::with_capacity(RUNS));
    for (run, at) in (first..).take(RUNS + 1).enumerate() {
        let started = Instant::now();
        document
            .apply_in_units(&OperationInUnits {
                start: at,
                end: at,
                text: "x".to_string(),
                author: "you".to_string(),
                revision: document.revision(),
            })
            .expect("a keystroke applies");
        let operation = milliseconds(started);
        let parsed = parse(document.text());
        let (comparison, now_held) = compare(&held, &parsed, &mut keys);
        let took = milliseconds(started);
        assert!(comparison.removed.is_empty());
        held = now_held;
        if run > 0 {
            operations.push(operation);
            keystrokes.push(took);
        }
    }
    report("keystroke", name, &keystrokes);
    operations.sort_by(f64::total_cmp);
    eprintln!(
        "core.operation-in-units.{name}: the operation alone took {:.3} ms (median of {RUNS})",
        operations[RUNS / 2]
    );
}

fn main() {
    for argument in std::env::args().skip(1) {
        let (name, file) = argument
            .split_once('=')
            .expect("each argument is NAME=FILE");
        let bytes = std::fs::read(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        measure(name, bytes);
    }
}
