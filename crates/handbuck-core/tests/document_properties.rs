//! The properties of the document model, for generated documents and for any text: what the
//! brief of the model asks to hold "for any document". The seed is fixed, so every run tries
//! the same cases. The tests marked slow are the same properties over many more cases, on
//! text that is far from Markdown as well: the fuzz run of `cargo xtask slow-check`, which
//! hands them a new seed each time and prints it.

mod common;

use common::{
    Counted, between_characters, cases, check_blocks, check_operation,
    comparing_and_applying_gives_the_new_list, conflicts_are_where_outsides_text_stands, document,
    fuzz_cases, merging_with_an_unchanged_side_gives_the_other, the_difference_gives_the_new_text,
};
use handbuck_core::document::{
    Applied, Author, Operation, OperationInUnits, PositionError, Positions, Replacement,
    SIZE_LIMIT, merge, parse, units_in,
};
use proptest::prelude::*;
use proptest::sample::Index;

/// A few words, with an emoji and a letter built from two characters among them.
fn words() -> impl Strategy<Value = String> {
    "[a-z]{1,8}( [a-z🦌]{1,6}| e\u{301}t\u{e9}){0,3}"
}

/// One piece of Markdown: every kind of block, written with `\n`.
fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        words().prop_map(|w| format!("# {w}")),
        words().prop_map(|w| format!("   ## {w} ##")),
        words().prop_map(|w| format!("{w}\n===")),
        (words(), words()).prop_map(|(a, b)| format!("{a} **{b}**\n{b} [text][name] `code`")),
        words().prop_map(|w| format!("{w} [name] and [other name][] with a note[^note][^gone]")),
        words().prop_map(|w| format!(
            "- {w}\n  - inside {w}\n    more\n\t- tab\n- last\n\n  loose {w}"
        )),
        words().prop_map(|w| format!("1. {w}\n2. two\n\n3) {w}")),
        words().prop_map(|w| format!("- [ ] {w}\n- [x] done")),
        (words(), words())
            .prop_map(|(a, b)| format!("| {a} | {b} |\n|---|:-:|\n| 1 | 🦌 |\n| {b} |")),
        words().prop_map(|w| format!("```rust\nfn {w}() {{}}\n\n```")),
        words().prop_map(|w| format!("~~~\n{w}\nnever closed")),
        words().prop_map(|w| format!("    {w}\n    code")),
        words().prop_map(|w| format!("> {w}\nlazy\n> - in a quote\n>\n> [!NOTE]\n> {w}")),
        words().prop_map(|w| format!("<details>\n<summary>{w}</summary>\n\n{w}\n\n</details>")),
        Just("---".to_string()),
        Just("* * *".to_string()),
        Just("[name]: https://example.com/a \"Title\"".to_string()),
        Just("[name]: /second\n[other name]: </x y>".to_string()),
        words().prop_map(|w| format!("[^note]: {w}\n    more of it\n\n    a second paragraph")),
        words().prop_map(|w| format!("---\ntitle: {w}\n---")),
        (3usize..110).prop_map(|levels| format!("{}deep", "> ".repeat(levels))),
        (95usize..106).prop_map(|levels| format!("{}---", "> ".repeat(levels))),
        (2usize..60).prop_map(|levels| {
            (0..levels)
                .map(|level| format!("{}- x\n", "  ".repeat(level)))
                .collect::<String>()
        }),
        "[ -~\t\n🦌\u{e9}\u{301}]{0,40}",
    ]
}

/// What stands between two pieces.
fn between() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        4 => Just("\n\n"),
        2 => Just("\n"),
        1 => Just("\n\n\n"),
        1 => Just("\n  \n"),
        1 => Just("\n\t\n\n"),
        1 => Just(""),
    ]
}

/// A document of several pieces, with one of the four kinds of line ending, with or without a
/// byte-order mark, with or without an ending on its last line.
fn markdown() -> impl Strategy<Value = String> {
    (
        prop::collection::vec((piece(), between()), 0..10),
        0usize..4,
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|(pieces, ending, mark, last_line_ends)| {
            let mut text: String = pieces
                .iter()
                .flat_map(|(piece, between)| [piece.as_str(), *between])
                .collect();
            if last_line_ends && !text.ends_with('\n') {
                text.push('\n');
            }
            let text = match ending {
                0 => text,
                1 => text.replace('\n', "\r\n"),
                2 => text.replace('\n', "\r"),
                _ => text
                    .split_inclusive('\n')
                    .enumerate()
                    .map(|(at, line)| {
                        if at % 2 == 0 {
                            line.replace('\n', "\r\n")
                        } else {
                            line.to_string()
                        }
                    })
                    .collect(),
            };
            if mark {
                format!("\u{feff}{text}")
            } else {
                text
            }
        })
}

/// Any text a document can be: mostly Markdown, sometimes the characters Markdown is made of
/// in any order, sometimes any characters at all.
fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![
        6 => markdown(),
        2 => "[-#>*_`~\\[\\]()!|:^<=+0-9a-c \t\n\r\\\\🦌\u{feff}]{0,200}",
        1 => any::<String>().prop_map(|text| text.replace('\0', " ")),
    ]
}

/// A short text to put into a document.
fn put_in() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        words(),
        Just("\n\n".to_string()),
        Just("\r\n".to_string()),
        "[ -~\n🦌]{0,20}",
    ]
}

/// A range of `text` between characters, from two places chosen anywhere.
fn range_in(text: &str, one: &Index, other: &Index) -> std::ops::Range<usize> {
    let one = between_characters(text, one.index(text.len() + 1));
    let other = between_characters(text, other.index(text.len() + 1));
    one.min(other)..one.max(other)
}

fn blocks_and_gaps_are_the_text(text: &str) {
    check_blocks(text);
}

/// Where one end of an operation is put, in the text of the revision it is made against.
#[derive(Debug, Clone)]
enum Place {
    /// Between two characters.
    Between(Index),
    /// At any offset, which may be inside a character.
    Anywhere(Index),
    /// Past the end of the text, by this much.
    PastTheEnd(u64),
    /// At a number no text can hold.
    NoText(u64),
}

fn place() -> impl Strategy<Value = Place> {
    let no_text = prop_oneof![
        Just(u64::MAX),
        Just(u64::MAX - 3),
        Just(u64::from(u32::MAX) + 1),
        Just(u64::from(u32::MAX)),
        Just(u64::from(u32::MAX) - 2),
        Just(SIZE_LIMIT as u64 + 1),
    ];
    prop_oneof![
        12 => any::<Index>().prop_map(Place::Between),
        2 => any::<Index>().prop_map(Place::Anywhere),
        1 => (1u64..5).prop_map(Place::PastTheEnd),
        1 => no_text.prop_map(Place::NoText),
    ]
}

/// One operation as a caller may send it, right or wrong.
#[derive(Debug, Clone)]
struct Tried {
    /// How many revisions before the current one it is made against. `None` is a revision
    /// the document has not reached.
    behind: Option<u64>,
    places: [Place; 2],
    /// Across the `Bridge`, with its positions in UTF-16 code units; or inside the core, in
    /// bytes.
    in_units: bool,
    author: &'static str,
    put_in: String,
}

fn tried() -> impl Strategy<Value = Tried> {
    let behind = prop_oneof![
        10 => Just(Some(0)),
        9 => (1u64..4).prop_map(Some),
        1 => Just(None),
    ];
    let author = prop_oneof![
        9 => Just("you"),
        9 => Just("outside"),
        1 => Just("an agent"),
    ];
    let put_in = prop_oneof![19 => put_in(), 1 => Just("a\0b".to_string())];
    (behind, [place(), place()], any::<bool>(), author, put_in).prop_map(
        |(behind, places, in_units, author, put_in)| Tried {
            behind,
            places,
            in_units,
            author,
            put_in,
        },
    )
}

/// One step of a run: one operation, or the two replacements of a difference applied together
/// against the text as it is, as a write from outside is.
#[derive(Debug, Clone)]
enum Step {
    One(Tried),
    Together([Index; 4], [String; 2]),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        7 => tried().prop_map(Step::One),
        1 => (any::<[Index; 4]>(), [put_in(), put_in()])
            .prop_map(|(places, put_in)| Step::Together(places, put_in)),
    ]
}

/// Moves a range over the operations applied since it was made, by the table of "Revisions"
/// in the specification, written out a second time. `None` is an overlap.
fn moved_by_the_table(mut range: (u64, u64), since: &[(u64, u64, u64)]) -> Option<(u64, u64)> {
    for &(start, removed, inserted) in since {
        if removed == 0 && inserted == 0 {
            continue;
        }
        if range.0 == range.1 && removed == 0 && range.0 == start {
            range = (start + inserted, start + inserted);
        } else if range.1 <= start {
        } else if range.0 >= start + removed {
            range = (range.0 - removed + inserted, range.1 - removed + inserted);
        } else {
            return None;
        }
    }
    Some(range)
}

/// What must hold for any run of operations a caller may send (T2, T9; findings 1 and 5 of
/// the review of 0.1.2): each is applied where the specification says, or refused with the
/// code the specification says, and a refused one leaves the text and the revision alone.
/// Operations come in bytes and in units, against the current revision and against older
/// ones, with positions that are right, inside a character, past the end, or numbers no text
/// can hold. Between them, differences of two replacements are applied together, as a write
/// from outside is, so that a late operation is also moved over those. What must come of each
/// is worked out here a second time, from the text of every revision, which this function
/// keeps and the document does not.
fn any_operation_is_applied_or_refused(text: &str, steps: &[Step]) {
    let mut document = document(text);
    // The text of every revision, and what was applied to leave each: where it started, how
    // much it removed and how much it put there, in bytes and in units.
    let mut texts = vec![text.to_string()];
    let mut applied: Vec<[(u64, u64, u64); 2]> = Vec::new();
    let mut inverses = Vec::new();
    let length =
        |text: &str, in_units: bool| (if in_units { units_in(text) } else { text.len() }) as u64;

    // What an applied replacement is remembered as: in bytes and in units of the text before.
    let remembered = |before: &str, range: &std::ops::Range<usize>, put_in: &str| {
        [
            (range.start as u64, range.len() as u64, put_in.len() as u64),
            (
                units_in(&before[..range.start]) as u64,
                units_in(&before[range.clone()]) as u64,
                units_in(put_in) as u64,
            ),
        ]
    };

    for step in steps {
        let now = texts[texts.len() - 1].clone();
        let current = document.revision();
        assert_eq!(current, texts.len() as u64 - 1);
        let one = match step {
            Step::One(one) => one,
            Step::Together(places, put_in) => {
                // Two replacements in ascending order, applied together. They count as
                // applied from the last to the first, each making a revision.
                let mut cuts: Vec<usize> = places
                    .iter()
                    .map(|place| between_characters(&now, place.index(now.len() + 1)))
                    .collect();
                cuts.sort_unstable();
                let (first, last) = (cuts[0]..cuts[1], cuts[2]..cuts[3]);
                let both = [
                    Replacement {
                        range: first.clone(),
                        text: put_in[0].clone(),
                    },
                    Replacement {
                        range: last.clone(),
                        text: put_in[1].clone(),
                    },
                ];
                let undo = document
                    .apply_difference(&both, Author::Outside)
                    .expect("a difference of two replacements applies");
                let mut after_the_last = now.clone();
                after_the_last.replace_range(last.clone(), &put_in[1]);
                let mut after_both = after_the_last.clone();
                after_both.replace_range(first.clone(), &put_in[0]);
                assert!(
                    document.text() == after_both,
                    "{step:?} was not applied together"
                );
                assert_eq!(document.revision(), current + 2);
                applied.push(remembered(&now, &last, &put_in[1]));
                applied.push(remembered(&after_the_last, &first, &put_in[0]));
                texts.push(after_the_last);
                texts.push(after_both);
                check_blocks(document.text());
                inverses.extend(undo);
                continue;
            }
        };
        let revision = match one.behind {
            Some(behind) => current.saturating_sub(behind),
            None => current + 1,
        };
        // An operation against a revision that is not reached yet has no text to be made in.
        let made_in = texts.get(revision as usize).unwrap_or(&now);
        let position = |place: &Place| match place {
            Place::Between(index) => {
                let bytes = between_characters(made_in, index.index(made_in.len() + 1));
                length(&made_in[..bytes], one.in_units)
            }
            Place::Anywhere(index) => {
                index.index(length(made_in, one.in_units) as usize + 1) as u64
            }
            Place::PastTheEnd(by) => length(made_in, one.in_units) + by,
            Place::NoText(number) => *number,
        };
        let (mut start, mut end) = (position(&one.places[0]), position(&one.places[1]));
        if matches!(one.places, [Place::Between(_), Place::Between(_)]) && start > end {
            (start, end) = (end, start);
        }

        // What must come of it: the first refusal of the table that holds, or the new text.
        let unit = usize::from(one.in_units);
        let since: Vec<(u64, u64, u64)> = applied
            .iter()
            .skip(revision as usize)
            .map(|both| both[unit])
            .collect();
        let in_bytes = |position: u64| -> Result<usize, PositionError> {
            if one.in_units {
                Positions::of(&now).units_to_bytes(position as usize)
            } else if position as usize > now.len() {
                Err(PositionError::OutOfRange)
            } else if !now.is_char_boundary(position as usize) {
                Err(PositionError::InsideACharacter)
            } else {
                Ok(position as usize)
            }
        };
        let expected: Result<std::ops::Range<usize>, &str> =
            if one.in_units && !matches!(one.author, "you" | "outside") {
                Err("author_unknown")
            } else if revision > current {
                Err("revision_unknown")
            } else if start > end || end > SIZE_LIMIT as u64 {
                Err("position_out_of_range")
            } else {
                match moved_by_the_table((start, end), &since) {
                    None => Err("operation_overlaps_a_later_change"),
                    Some(moved) => match (in_bytes(moved.0), in_bytes(moved.1)) {
                        (Err(PositionError::OutOfRange), _)
                        | (_, Err(PositionError::OutOfRange)) => Err("position_out_of_range"),
                        (Err(PositionError::InsideACharacter), _)
                        | (_, Err(PositionError::InsideACharacter)) => {
                            Err("position_inside_a_character")
                        }
                        (Ok(_), Ok(_)) if one.put_in.contains('\0') => {
                            Err("operation_text_is_not_text")
                        }
                        (Ok(start), Ok(end)) => Ok(start..end),
                    },
                }
            };

        let result = if one.in_units {
            document.apply_in_units(&OperationInUnits {
                start,
                end,
                text: one.put_in.clone(),
                author: one.author.to_string(),
                revision,
            })
        } else {
            let in_the_core = |position: u64| usize::try_from(position).unwrap_or(usize::MAX);
            document.apply(&Operation {
                replacement: Replacement {
                    range: std::ops::Range {
                        start: in_the_core(start),
                        end: in_the_core(end),
                    },
                    text: one.put_in.clone(),
                },
                author: Author::Outside,
                revision,
            })
        };

        match (result, expected) {
            (Ok(change), Ok(range)) => {
                let mut after = now.clone();
                after.replace_range(range.clone(), &one.put_in);
                assert!(
                    document.text() == after,
                    "{one:?} was not applied at {range:?}"
                );
                assert_eq!(document.revision(), current + 1);
                assert_eq!(change.revision, current + 1);
                let in_bytes = Applied {
                    start: range.start,
                    removed: range.len(),
                    inserted: one.put_in.len(),
                };
                assert_eq!(change.applied, in_bytes);
                applied.push(remembered(&now, &range, &one.put_in));
                // An operation in units lands where it would have landed had it been
                // converted in its own revision and moved in bytes.
                if one.in_units {
                    let own = Positions::of(made_in);
                    let converted = (
                        own.units_to_bytes(start as usize).expect("a position") as u64,
                        own.units_to_bytes(end as usize).expect("a position") as u64,
                    );
                    let before: Vec<(u64, u64, u64)> = applied[..applied.len() - 1]
                        .iter()
                        .skip(revision as usize)
                        .map(|both| both[0])
                        .collect();
                    assert_eq!(
                        moved_by_the_table(converted, &before),
                        Some((range.start as u64, range.end as u64))
                    );
                }
                check_blocks(document.text());
                inverses.push(change.inverse);
                texts.push(after);
            }
            (Err(error), Err(code)) => {
                assert_eq!(error.code(), code, "{one:?}");
                assert!(document.text() == now, "a refusal changed the text");
                assert_eq!(document.revision(), current, "a refusal made a revision");
            }
            (Ok(_), Err(code)) => panic!("{one:?} was applied; it must be refused with {code}"),
            (Err(error), Ok(range)) => {
                panic!(
                    "{one:?} was refused with {}; it applies at {range:?}",
                    error.code()
                )
            }
        }
    }

    // Undone from the last to the first, the first text comes back byte for byte.
    for inverse in inverses.into_iter().rev() {
        let revision = document.revision();
        document
            .apply(&Operation {
                replacement: inverse,
                author: Author::You,
                revision,
            })
            .expect("an inverse applies");
    }
    assert!(document.text() == text, "the first text did not come back");
}

/// What must hold for a merge when inside changed a range from the middle of one block into
/// the middle of a later one, and outside changed one of the blocks that range touches (T4;
/// the property of the brief, and finding 5 of the review of 0.1.2): one conflict, for all of
/// those blocks. The merged text holds outside's there, and the conflict holds inside's.
/// Returns whether the document had such blocks.
fn a_change_across_blocks_conflicts_for_all_of_them(
    base: &str,
    blocks: &[Index; 3],
    cuts: &[Index; 2],
) -> bool {
    let top = parse(base).blocks;
    if top.len() < 3 {
        return false;
    }
    let first = blocks[0].index(top.len() - 1);
    let last = first + 1 + blocks[1].index(top.len() - first - 1);
    let changed = first + blocks[2].index(last - first + 1);
    // A place strictly inside a block, between two characters.
    let inside_of = |block: usize, cut: &Index| {
        let range = top[block].range.clone();
        let places: Vec<usize> = base[range.clone()]
            .char_indices()
            .skip(1)
            .map(|(at, _)| range.start + at)
            .collect();
        (!places.is_empty()).then(|| places[cut.index(places.len())])
    };
    let (Some(start), Some(end)) = (inside_of(first, &cuts[0]), inside_of(last, &cuts[1])) else {
        return false;
    };
    // Each side puts in a line no generated document holds, so that the difference by lines
    // cannot take the change for another one that gives the same text.
    let (by_inside, by_outside) = ("⟦inside⟧", "⟦outside⟧\n");
    let mut inside = base.to_string();
    inside.replace_range(start..end, by_inside);
    let mut outside = base.to_string();
    outside.replace_range(top[changed].range.clone(), by_outside);

    let merged = merge(base, &inside, &outside);
    // The conflict covers the blocks from the first to the last. A byte-order mark stands in
    // the first line of the text and in its first gap, so a change to that line claims that
    // gap too, and the conflict then starts at the mark.
    let first_line = match base.find(['\n', '\r']) {
        Some(ending) if base[ending..].starts_with("\r\n") => ending + 2,
        Some(ending) => ending + 1,
        None => base.len(),
    };
    let in_the_first_line = |at: usize| at < first_line;
    let with_the_mark = base.starts_with('\u{feff}')
        && (in_the_first_line(start) || in_the_first_line(top[changed].range.start));
    let from = if with_the_mark {
        0
    } else {
        top[first].range.start
    };
    let to = top[last].range.end;
    let outsides = from..to - top[changed].range.len() + by_outside.len();
    let insides = from..to - (end - start) + by_inside.len();
    assert!(merged.text == outside, "the merged text is not outside's");
    assert_eq!(
        merged.conflicts.len(),
        1,
        "blocks {first} to {last}, outside changed {changed}"
    );
    assert_eq!(merged.conflicts[0].range, outsides);
    assert!(
        merged.conflicts[0].inside == inside[insides],
        "the conflict does not hold inside's text for blocks {first} to {last}"
    );
    true
}

fn an_operation_changes_only_its_range(text: &str, one: &Index, other: &Index, put_in: &str) {
    let mut document = document(text);
    check_operation(&mut document, text, range_in(text, one, other), put_in);
}

proptest! {
    #![proptest_config(cases(300))]

    /// Protects T1 at the level of the model: for any text, the top-level blocks and the gaps
    /// are the text's bytes again, and a gap holds only blank lines.
    #[test]
    fn the_blocks_and_gaps_of_any_text_are_the_text(text in any_text()) {
        blocks_and_gaps_are_the_text(&text);
    }

    /// Protects T2: for any text and any range, an operation changes the bytes of its range
    /// and no other, and its inverse gives the original bytes back. A byte-order mark and any
    /// line ending outside the range are among the bytes that stay.
    #[test]
    fn an_operation_on_any_text_changes_only_its_range(
        text in any_text(), one in any::<Index>(), other in any::<Index>(), put_in in put_in()
    ) {
        an_operation_changes_only_its_range(&text, &one, &other, &put_in);
    }

    /// Protects T2 for a block: deleting any block of any document, at any depth, leaves every
    /// other byte as it was.
    #[test]
    fn deleting_any_block_leaves_the_rest(text in markdown(), which in any::<Index>()) {
        let parsed = parse(&text);
        let blocks = common::every_block(&parsed.blocks);
        if !blocks.is_empty() {
            let range = blocks[which.index(blocks.len())].range.clone();
            check_operation(&mut document(&text), &text, range, "");
        }
    }

    /// Protects the property of the brief: the difference between any two texts, applied to
    /// the first, gives the second, and its inverses give the first back.
    #[test]
    fn the_difference_of_any_two_texts_gives_the_second(old in any_text(), new in any_text()) {
        the_difference_gives_the_new_text(&old, &new);
    }

    /// Protects the same for two texts that are close, which is what a write from outside is:
    /// a text, and the text after two changes.
    #[test]
    fn the_difference_of_a_text_and_its_edit_gives_the_edit(
        text in markdown(), places in any::<[Index; 4]>(), first in put_in(), second in put_in()
    ) {
        let mut edited = document(&text);
        for (pair, put_in) in [(&places[..2], &first), (&places[2..], &second)] {
            let now = edited.text().to_string();
            let revision = edited.revision();
            edited.apply(&Operation {
                replacement: Replacement { range: range_in(&now, &pair[0], &pair[1]), text: put_in.clone() },
                author: Author::You,
                revision,
            }).expect("an edit");
        }
        the_difference_gives_the_new_text(&text, edited.text());
    }

    /// Protects the property of the brief: comparing two block lists and applying the result
    /// to the first gives the second, for unrelated texts and for a text and its edit, and no
    /// key is used twice.
    #[test]
    fn comparing_any_two_block_lists_and_applying_gives_the_second(
        old in any_text(), unrelated in any_text(), one in any::<Index>(), other in any::<Index>(),
        put_in in put_in()
    ) {
        let mut keys = Counted(0);
        comparing_and_applying_gives_the_new_list(&old, &unrelated, &mut keys);
        let mut edited = old.clone();
        edited.replace_range(range_in(&old, &one, &other), &put_in);
        comparing_and_applying_gives_the_new_list(&old, &edited, &mut keys);
        comparing_and_applying_gives_the_new_list(&old, &old, &mut keys);
    }

    /// Protects T4 and the property of the brief: a merge of two sides that changed different
    /// blocks contains both changes and has no conflict.
    #[test]
    fn a_merge_of_changes_to_different_blocks_holds_both(
        base in markdown(), one in any::<Index>(), other in any::<Index>()
    ) {
        let blocks = parse(&base).blocks;
        if blocks.len() >= 2 {
            let first = one.index(blocks.len() - 1);
            let second = first + 1 + other.index(blocks.len() - first - 1);
            let (first, second) = (blocks[first].range.clone(), blocks[second].range.clone());
            let with = |ranges: &[(&std::ops::Range<usize>, &str)]| {
                let mut text = base.clone();
                for (range, put_in) in ranges.iter().rev() {
                    text.replace_range((*range).clone(), put_in);
                }
                text
            };
            let (by_inside, by_outside) = ("inside changed this 🦌\n", "outside changed that\n");
            for (inside_range, outside_range) in [(&first, &second), (&second, &first)] {
                let merged = merge(
                    &base,
                    &with(&[(inside_range, by_inside)]),
                    &with(&[(outside_range, by_outside)]),
                );
                prop_assert_eq!(&merged.conflicts, &Vec::new());
                let mut both = [(inside_range, by_inside), (outside_range, by_outside)];
                both.sort_by_key(|(range, _)| range.start);
                prop_assert_eq!(merged.text, with(&both));
            }
        }
    }

    /// Protects T4 and the property of the brief (finding 5 of the review of 0.1.2): in any
    /// document, a change by inside that runs from the middle of one block into the middle of
    /// a later one conflicts with a change by outside to any block it touches, and the one
    /// conflict covers all of those blocks.
    #[test]
    fn a_merge_reports_its_conflict_for_every_block_a_change_touches(
        base in markdown(), blocks in any::<[Index; 3]>(), cuts in any::<[Index; 2]>()
    ) {
        a_change_across_blocks_conflicts_for_all_of_them(&base, &blocks, &cuts);
    }

    /// Protects T2 and T9 (findings 1 and 5 of the review of 0.1.2): any operation a caller
    /// may send, in bytes or in units, late or not, with positions that are right or wrong,
    /// is applied where the specification says or refused with its code, and a refusal
    /// leaves the document alone. Differences applied together come in between.
    #[test]
    fn any_operation_on_any_text_is_applied_or_refused_with_the_document_unchanged(
        text in any_text(), steps in prop::collection::vec(step(), 1..8)
    ) {
        any_operation_is_applied_or_refused(&text, &steps);
    }

    /// Protects the property of the brief: a merge of identical sides is that side, and a side
    /// that changed nothing gives the other side, for any two texts.
    #[test]
    fn a_merge_with_an_unchanged_or_equal_side_is_the_other_side(base in any_text(), side in any_text()) {
        merging_with_an_unchanged_side_gives_the_other(&base, &side);
    }

    /// Protects T4: for any three texts, every conflict is a range of the merged text that
    /// holds outside's text, with inside's text beside it.
    #[test]
    fn the_conflicts_of_any_merge_hold_outsides_text(
        base in markdown(), inside in markdown(), outside in any_text()
    ) {
        conflicts_are_where_outsides_text_stands(&base, &inside, &outside);
    }

    /// Protects the three forms of a position: for any text, bytes and units convert both
    /// ways at every character, units and line with column convert both ways, and a position
    /// inside a character is refused.
    #[test]
    fn the_positions_of_any_text_convert_both_ways(text in any_text()) {
        let positions = Positions::of(&text);
        prop_assert_eq!(units_in(&text), text.encode_utf16().count());
        let mut units = 0;
        let mut line_starts = 1;
        for (bytes, character) in text.char_indices().chain([(text.len(), ' ')]) {
            prop_assert_eq!(positions.bytes_to_units(bytes), Ok(units));
            prop_assert_eq!(positions.units_to_bytes(units), Ok(bytes));
            let line_column = positions.units_to_line_column(units).expect("a line and column");
            prop_assert_eq!(positions.line_column_to_units(line_column), Ok(units));
            if bytes < text.len() {
                for inside in 1..character.len_utf8() {
                    prop_assert_eq!(
                        positions.bytes_to_units(bytes + inside),
                        Err(PositionError::InsideACharacter)
                    );
                }
                if character.len_utf16() == 2 {
                    prop_assert_eq!(positions.units_to_bytes(units + 1), Err(PositionError::InsideACharacter));
                }
                units += character.len_utf16();
                let rest = &text[bytes..];
                if rest.starts_with('\n') || (rest.starts_with('\r') && !rest.starts_with("\r\n")) {
                    line_starts += 1;
                }
            }
        }
        prop_assert_eq!(positions.lines(), line_starts);
        prop_assert_eq!(positions.units_to_bytes(units + 1), Err(PositionError::OutOfRange));
    }

    /// Protects revisions: two operations made against the same revision that do not overlap
    /// give the same text in either order of arrival, in bytes and across the `Bridge` in
    /// units, and the same as when they are applied together as a difference.
    #[test]
    fn two_operations_against_one_revision_give_one_text_in_any_order(
        text in any_text(), places in any::<[Index; 4]>(), first in put_in(), second in put_in()
    ) {
        let mut cuts: Vec<usize> = places
            .iter()
            .map(|place| between_characters(&text, place.index(text.len() + 1)))
            .collect();
        cuts.sort_unstable();
        let (one, other) = (cuts[0]..cuts[1], cuts[2]..cuts[3]);
        // Two insertions at the same place keep the order they arrived in, which is not one text.
        if !(one.is_empty() && other.is_empty() && one.start == other.start) {
            let replacements = [
                Replacement { range: one, text: first },
                Replacement { range: other, text: second },
            ];
            let mut together = document(&text);
            together.apply_difference(&replacements, Author::You).expect("together");
            let positions = Positions::of(&text);
            for order in [[0, 1], [1, 0]] {
                let mut in_bytes = document(&text);
                let mut in_units = document(&text);
                for which in order {
                    let Replacement { range, text: put_in } = &replacements[which];
                    in_bytes.apply(&Operation {
                        replacement: replacements[which].clone(),
                        author: Author::You,
                        revision: 0,
                    }).expect("in bytes");
                    in_units.apply_in_units(&OperationInUnits {
                        start: positions.bytes_to_units(range.start).expect("a position") as u64,
                        end: positions.bytes_to_units(range.end).expect("a position") as u64,
                        text: put_in.clone(),
                        author: "outside".to_string(),
                        revision: 0,
                    }).expect("in units");
                }
                prop_assert_eq!(in_bytes.text(), together.text());
                prop_assert_eq!(in_units.text(), together.text());
            }
        }
    }
}

proptest! {
    #![proptest_config(fuzz_cases(20_000))]

    /// Protects T9, as the fuzz run of the parser: twenty thousand texts, many far from
    /// Markdown, are parsed without a panic, and the blocks and gaps of each are the text.
    #[test]
    #[ignore = "slow"]
    fn fuzz_the_parser(text in any_text()) {
        blocks_and_gaps_are_the_text(&text);
    }

    /// Protects T2 and T9, as the fuzz run of applying operations (findings 1 and 5 of the
    /// review of 0.1.2): on twenty thousand texts, a run of operations as a caller may send
    /// them is applied or refused: in bytes and in units, against the current revision and
    /// against older ones, with positions that are right, inside a character, past the end,
    /// or numbers no text can hold, and between them differences applied together. Each
    /// lands where the specification says or is refused with its code and leaves the document
    /// alone. The text is parsed after each that is applied, all are undone, and the first
    /// text comes back byte for byte.
    #[test]
    #[ignore = "slow"]
    fn fuzz_applying_operations(
        text in any_text(), steps in prop::collection::vec(step(), 1..8)
    ) {
        any_operation_is_applied_or_refused(&text, &steps);
    }

    /// Protects the difference and the merge on many more texts than the fast run tries.
    #[test]
    #[ignore = "slow"]
    fn fuzz_the_difference_and_the_merge(
        base in any_text(), inside in any_text(), outside in any_text()
    ) {
        the_difference_gives_the_new_text(&base, &inside);
        merging_with_an_unchanged_side_gives_the_other(&base, &outside);
        conflicts_are_where_outsides_text_stands(&base, &inside, &outside);
        let mut keys = Counted(0);
        comparing_and_applying_gives_the_new_list(&inside, &outside, &mut keys);
    }

    /// Protects T4, as the fuzz run of the merge (finding 5 of the review of 0.1.2): on twenty
    /// thousand documents, a change across blocks conflicts for every block it touches.
    #[test]
    #[ignore = "slow"]
    fn fuzz_a_change_across_blocks(
        base in markdown(), blocks in any::<[Index; 3]>(), cuts in any::<[Index; 2]>()
    ) {
        a_change_across_blocks_conflicts_for_all_of_them(&base, &blocks, &cuts);
    }
}
