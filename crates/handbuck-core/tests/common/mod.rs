//! What the tests of the document model share: what must hold for any text, and how the
//! property tests are run.
#![allow(dead_code)]

pub mod judge;

use std::ops::Range;

use handbuck_core::document::{
    Answer, Author, Block, BlockKey, BlockKind, Document, NESTING_LIMIT, NewKeys, Operation,
    Replacement, compare, difference, hold, merge, parse,
};
use proptest::test_runner::{Config, RngSeed};

/// The seed of the property tests, and of a fuzz run that is handed no other.
const SEED: u64 = 20_261_229;

/// The variable a fuzz run reads its seed from.
const FUZZ_SEED: &str = "HANDBUCK_FUZZ_SEED";

/// How the property tests are run: a fixed seed, so that every run tries the same cases, and
/// nothing written to disk.
pub fn cases(count: u32) -> Config {
    seeded(count, SEED)
}

/// How the fuzz runs are run: with the seed that is handed in from outside, in the variable
/// `HANDBUCK_FUZZ_SEED`, so that a run can try texts no run tried before; without one, with the
/// fixed seed. `cargo xtask slow-check` hands a new one in each time and prints it. The seed is
/// printed here too, where a failing test shows it: the same seed repeats the same texts.
pub fn fuzz_cases(count: u32) -> Config {
    let seed = match std::env::var(FUZZ_SEED) {
        Ok(given) => given
            .parse()
            .unwrap_or_else(|_| panic!("{FUZZ_SEED} is {given:?}, which is no whole number")),
        Err(_) => SEED,
    };
    eprintln!("this fuzz run has the seed {seed}; {FUZZ_SEED}={seed} repeats it");
    seeded(count, seed)
}

fn seeded(count: u32, seed: u64) -> Config {
    Config {
        cases: count,
        rng_seed: RngSeed::Fixed(seed),
        failure_persistence: None,
        ..Config::default()
    }
}

pub fn document(text: &str) -> Document {
    Document::from_bytes(text.as_bytes().to_vec()).expect("a document")
}

/// The largest position at or before `at` that is between two characters.
pub fn between_characters(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// Every block of a tree, with the blocks inside each after it.
pub fn every_block(blocks: &[Block]) -> Vec<&Block> {
    let mut all = Vec::new();
    let mut waiting: Vec<&Block> = blocks.iter().rev().collect();
    while let Some(block) = waiting.pop() {
        all.push(block);
        waiting.extend(block.blocks.iter().rev());
    }
    all
}

/// What must hold for the blocks of any text (T1 at the level of the model): the top-level
/// blocks and the gaps are the text again, a gap holds only blank lines, a block inside another
/// lies inside it and after the one before it, and nothing is nested deeper than the limit.
/// Returns how many blocks the text has.
pub fn check_blocks(text: &str) -> usize {
    let parsed = parse(text);
    assert_eq!(parsed.fingerprints.len(), parsed.blocks.len());
    let gaps = parsed.gaps(text.len());
    assert_eq!(gaps.len(), parsed.blocks.len() + 1);
    // A byte-order mark is in the first gap and never in a block.
    if text.starts_with('\u{feff}') {
        assert!(
            gaps[0].end >= '\u{feff}'.len_utf8(),
            "the byte-order mark is in a block"
        );
    }
    let mut together = String::with_capacity(text.len());
    for (at, gap) in gaps.iter().enumerate() {
        assert!(gap.start <= gap.end, "the gap {gap:?} is backwards");
        let held = &text[gap.clone()];
        let held = if at == 0 {
            held.strip_prefix('\u{feff}').unwrap_or(held)
        } else {
            held
        };
        assert!(
            held.bytes()
                .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r')),
            "the gap {gap:?} holds {held:?}"
        );
        together.push_str(&text[gap.clone()]);
        if let Some(block) = parsed.blocks.get(at) {
            assert_eq!(gap.end, block.range.start);
            assert!(
                !block.range.is_empty(),
                "the block at {:?} is empty",
                block.range
            );
            together.push_str(&text[block.range.clone()]);
        }
    }
    assert_eq!(
        together.as_bytes(),
        text.as_bytes(),
        "the blocks and gaps are not the text"
    );

    fn check_inside(text: &str, block: &Block, level: usize) -> usize {
        assert!(level <= NESTING_LIMIT + 1, "a block at level {level}");
        assert_eq!(level == NESTING_LIMIT + 1, block.kind == BlockKind::TooDeep);
        assert!(text.is_char_boundary(block.range.start) && text.is_char_boundary(block.range.end));
        let mut after = block.range.start;
        let mut count = 1;
        for inside in &block.blocks {
            assert!(
                after <= inside.range.start
                    && inside.range.start <= inside.range.end
                    && inside.range.end <= block.range.end,
                "{:?} at {:?} is not inside {:?} at {:?}, after {after}",
                inside.kind,
                inside.range,
                block.kind,
                block.range
            );
            after = inside.range.end;
            count += check_inside(text, inside, level + 1);
        }
        count
    }
    parsed
        .blocks
        .iter()
        .map(|block| check_inside(text, block, 1))
        .sum()
}

/// What must hold for one operation on any text (T2): the bytes of its range change and no
/// other, and the inverse gives the original bytes back. The document is left as it was found.
pub fn check_operation(document: &mut Document, original: &str, range: Range<usize>, text: &str) {
    let revision = document.revision();
    let change = document
        .apply(&Operation {
            replacement: Replacement {
                range: range.clone(),
                text: text.to_string(),
            },
            author: Author::You,
            revision,
        })
        .unwrap_or_else(|error| panic!("{range:?} was refused with {}", error.code()));
    let now = document.text().as_bytes();
    let before = original.as_bytes();
    assert_eq!(now.len(), before.len() - range.len() + text.len());
    assert!(
        now[..range.start] == before[..range.start],
        "bytes before {range:?} changed"
    );
    assert!(
        now[range.start + text.len()..] == before[range.end..],
        "bytes after {range:?} changed"
    );
    assert!(now[range.start..range.start + text.len()] == *text.as_bytes());
    let undo = Operation {
        replacement: change.inverse,
        author: Author::You,
        revision: change.revision,
    };
    document.apply(&undo).expect("the inverse applies");
    assert!(
        document.text().as_bytes() == before,
        "the inverse of {range:?} did not give the text back"
    );
}

/// Keys counted up from 1.
pub struct Counted(pub u64);

impl NewKeys for Counted {
    fn new_key(&mut self) -> BlockKey {
        self.0 += 1;
        BlockKey(self.0)
    }
}

pub fn the_difference_gives_the_new_text(old: &str, new: &str) {
    let replacements = difference(old, new);
    let mut after = None;
    for replacement in &replacements {
        assert!(
            after.is_none_or(|after| replacement.range.start > after),
            "{replacements:?}"
        );
        assert!(!replacement.range.is_empty() || !replacement.text.is_empty());
        after = Some(replacement.range.end);
    }
    let mut document = document(old);
    let inverses = document
        .apply_difference(&replacements)
        .unwrap_or_else(|error| panic!("the difference was refused with {}", error.code()));
    assert_eq!(document.text(), new);
    assert_eq!(document.revision(), replacements.len() as u64);
    document
        .apply_difference(&inverses)
        .expect("the inverses apply");
    assert_eq!(document.text(), old);
}

/// Compares the blocks of `old` and `new`, and rebuilds the new list from the old one and the
/// result. Returns what is held afterwards, for another round.
pub fn comparing_and_applying_gives_the_new_list(old: &str, new: &str, keys: &mut Counted) {
    let old_parsed = parse(old);
    let held = hold(&old_parsed, keys);
    let new_parsed = parse(new);
    let (comparison, now_held) = compare(&held, &new_parsed, keys);
    assert_eq!(comparison.blocks.len(), new_parsed.blocks.len());

    let mut seen: Vec<BlockKey> = comparison.blocks.iter().map(|block| block.key).collect();
    seen.extend(&comparison.removed);
    seen.sort();
    assert!(
        seen.windows(2).all(|pair| pair[0] != pair[1]),
        "a key appears twice"
    );
    // Every old key has an answer, and no key comes from nowhere.
    for old_block in &held {
        assert!(
            seen.binary_search(&old_block.key).is_ok(),
            "the key {:?} is lost",
            old_block.key
        );
    }

    for (at, block) in comparison.blocks.iter().enumerate() {
        assert_eq!(block.range, new_parsed.blocks[at].range);
        assert_eq!(now_held[at].key, block.key);
        assert_eq!(now_held[at].fingerprint, new_parsed.fingerprints[at]);
        let new_source = &new[block.range.clone()];
        match block.answer {
            // Applying the result: a kept or moved block is taken from the old list by its key.
            Answer::Kept | Answer::Moved => {
                let old_at = held
                    .iter()
                    .position(|old_block| old_block.key == block.key)
                    .expect("a kept or moved block is in the old list");
                assert_eq!(&old[old_parsed.blocks[old_at].range.clone()], new_source);
                assert_eq!(old_parsed.blocks[old_at].kind, new_parsed.blocks[at].kind);
                assert_eq!(held[old_at].fingerprint, new_parsed.fingerprints[at]);
            }
            Answer::Changed => {
                assert!(held.iter().any(|old_block| old_block.key == block.key));
            }
            Answer::Added => {
                assert!(held.iter().all(|old_block| old_block.key != block.key));
            }
        }
    }
    // The kept blocks are in the same order in both lists.
    let kept_in_old: Vec<usize> = comparison
        .blocks
        .iter()
        .filter(|block| block.answer == Answer::Kept)
        .map(|block| {
            held.iter()
                .position(|old_block| old_block.key == block.key)
                .expect("kept")
        })
        .collect();
    assert!(
        kept_in_old.windows(2).all(|pair| pair[0] < pair[1]),
        "kept blocks changed order"
    );
}

pub fn merging_with_an_unchanged_side_gives_the_other(base: &str, side: &str) {
    for merged in [
        merge(base, side, base),
        merge(base, base, side),
        merge(base, side, side),
    ] {
        assert_eq!(merged.text, side);
        assert!(merged.conflicts.is_empty(), "{:?}", merged.conflicts);
    }
}

pub fn conflicts_are_where_outsides_text_stands(base: &str, inside: &str, outside: &str) {
    let merged = merge(base, inside, outside);
    let mut after = 0;
    for conflict in &merged.conflicts {
        assert!(after <= conflict.range.start && conflict.range.start <= conflict.range.end);
        assert!(conflict.range.end <= merged.text.len());
        assert!(merged.text.is_char_boundary(conflict.range.start));
        assert!(merged.text.is_char_boundary(conflict.range.end));
        assert!(
            outside.contains(&merged.text[conflict.range.clone()]),
            "not outside's text"
        );
        assert!(inside.contains(&conflict.inside), "not inside's text");
        after = conflict.range.end;
    }
}

/// What must hold for the HTML of any text (T6, T9, and the property of the brief that every
/// block of every corpus document renders): every block is in one piece, every piece holds
/// only what is on the profile's lists, by the judge, and the first pieces asked for alone are
/// the first pieces of the whole. Returns how many pieces the text has.
pub fn check_rendering(text: &str) -> usize {
    use handbuck_core::profile::{Settings, render};
    let parsed = parse(text);
    let count = parsed.blocks.len();
    let settings = Settings::default();
    let whole = render(text, &parsed, &settings, 0..count);
    let mut at = 0;
    for piece in &whole {
        assert_eq!(piece.blocks.start, at);
        at = piece.blocks.end;
        judge::hold(&piece.html, "a piece of the text");
    }
    assert_eq!(at, count);
    let first = render(text, &parsed, &settings, 0..count.min(40));
    assert_eq!(first[..], whole[..first.len()]);
    whole.len()
}
