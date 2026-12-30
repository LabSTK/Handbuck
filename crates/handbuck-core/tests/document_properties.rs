//! The properties of the document model, for generated documents and for any text: what the
//! brief of the model asks to hold "for any document". The seed is fixed, so every run tries
//! the same cases. The tests marked slow are the same properties over many more cases, on
//! text that is far from Markdown as well: the fuzz run of `cargo xtask slow-check`.

mod common;

use common::{
    Counted, between_characters, cases, check_blocks, check_operation,
    comparing_and_applying_gives_the_new_list, conflicts_are_where_outsides_text_stands, document,
    merging_with_an_unchanged_side_gives_the_other, the_difference_gives_the_new_text,
};
use handbuck_core::document::{
    Author, Operation, OperationInUnits, PositionError, Positions, Replacement, merge, parse,
    units_in,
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
    #![proptest_config(cases(20_000))]

    /// Protects T9, as the fuzz run of the parser: twenty thousand texts, many far from
    /// Markdown, are parsed without a panic, and the blocks and gaps of each are the text.
    #[test]
    #[ignore = "slow"]
    fn fuzz_the_parser(text in any_text()) {
        blocks_and_gaps_are_the_text(&text);
    }

    /// Protects T2 and T9, as the fuzz run of applying operations: on twenty thousand texts, a
    /// run of operations is applied and undone, the text is parsed after each, and the first
    /// text comes back byte for byte.
    #[test]
    #[ignore = "slow"]
    fn fuzz_applying_operations(
        text in any_text(),
        operations in prop::collection::vec((any::<Index>(), any::<Index>(), put_in()), 1..8)
    ) {
        let mut document = document(&text);
        let mut inverses = Vec::new();
        for (one, other, put_in) in &operations {
            let now = document.text().to_string();
            let range = range_in(&now, one, other);
            let revision = document.revision();
            let change = document.apply(&Operation {
                replacement: Replacement { range: range.clone(), text: put_in.clone() },
                author: Author::Outside,
                revision,
            }).expect("an operation between characters applies");
            prop_assert_eq!(&document.text()[..range.start], &now[..range.start]);
            prop_assert_eq!(&document.text()[range.start + put_in.len()..], &now[range.end..]);
            check_blocks(document.text());
            inverses.push(change.inverse);
        }
        for inverse in inverses.into_iter().rev() {
            let revision = document.revision();
            document.apply(&Operation { replacement: inverse, author: Author::You, revision })
                .expect("an inverse applies");
        }
        prop_assert_eq!(document.text(), text);
    }

    /// Protects the difference and the merge on many more texts than the fast run tries.
    #[test]
    #[ignore = "slow"]
    fn fuzz_the_difference_and_the_merge(base in any_text(), inside in any_text(), outside in any_text()) {
        the_difference_gives_the_new_text(&base, &inside);
        merging_with_an_unchanged_side_gives_the_other(&base, &outside);
        conflicts_are_where_outsides_text_stands(&base, &inside, &outside);
        let mut keys = Counted(0);
        comparing_and_applying_gives_the_new_list(&inside, &outside, &mut keys);
    }
}
