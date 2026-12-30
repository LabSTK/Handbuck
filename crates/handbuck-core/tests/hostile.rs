//! Hostile documents: files that are wrong or mean, made here and never stored. Each ends in
//! its error or in a document that holds the properties, and none panics (T9). No test can
//! hold a time. Where work could grow with the square of a text's size, the work is counted
//! and the count is held, as for the difference of two texts. The large ones are marked slow.

mod common;

use common::{
    check_blocks, check_operation, conflicts_are_where_outsides_text_stands, document,
    merging_with_an_unchanged_side_gives_the_other, the_difference_gives_the_new_text,
};
use handbuck_core::document::{
    Block, BlockKind, DIFFERENCE_SEARCH_LIMIT, Document, DocumentError, SIZE_LIMIT, difference,
    difference_and_its_work, merge, parse,
};

fn deepest(blocks: &[Block]) -> usize {
    let mut deepest = 0;
    let mut waiting: Vec<(&Block, usize)> = blocks.iter().map(|block| (block, 1)).collect();
    while let Some((block, level)) = waiting.pop() {
        deepest = deepest.max(level);
        waiting.extend(block.blocks.iter().map(|inside| (inside, level + 1)));
    }
    deepest
}

fn holds_a_block_that_is_too_deep(blocks: &[Block]) -> bool {
    common::every_block(blocks)
        .iter()
        .any(|block| block.kind == BlockKind::TooDeep && block.code() == Some("nesting_too_deep"))
}

/// Protects T9 and the code `nesting_too_deep`: ten thousand quotes inside each other, and
/// lists nested as deep as a megabyte allows, open as documents. What is too deep is one block
/// shown as source, the tree stops at the limit, and the blocks are still the text.
#[test]
fn nesting_far_past_the_limit_opens_and_stops_at_the_limit() {
    let quotes = format!("before\n\n{}deep\n\nafter\n", "> ".repeat(10_000));
    let lists: String = (0..1000)
        .map(|level| format!("{}- x\n", "  ".repeat(level)))
        .collect();
    let mixed = format!("{}{}", "> - ".repeat(3000), "x\n");
    // A rule opens nothing, and is held to the limit all the same.
    let rule = format!("{}---\n", "> ".repeat(100));
    for text in [quotes, lists, mixed, rule] {
        check_blocks(&text);
        let parsed = parse(&text);
        assert_eq!(deepest(&parsed.blocks), 101);
        assert!(holds_a_block_that_is_too_deep(&parsed.blocks));
        // Such a document can still be edited: the block that is too deep is deleted.
        let too_deep = common::every_block(&parsed.blocks)
            .into_iter()
            .find(|block| block.kind == BlockKind::TooDeep)
            .expect("a block that is too deep")
            .range
            .clone();
        check_operation(&mut document(&text), &text, too_deep, "");
    }
}

/// Protects T9: text built to make a parser work hard is parsed, and its blocks are the text.
/// Each of these is tens of thousands of the same mark.
#[test]
fn text_built_to_be_hard_to_parse_is_parsed() {
    let many = 50_000;
    let texts = [
        "[".repeat(many),
        format!("{}x{}", "[".repeat(many), "](u)".repeat(many)),
        "*".repeat(many),
        format!("{}x{}", "*_".repeat(many), "_*".repeat(many)),
        "`".repeat(many),
        "<".repeat(many),
        "<!--".repeat(many),
        "|".repeat(many),
        format!("{}\n{}\n", "|a".repeat(5000), "|-".repeat(5000)),
        "\r".repeat(many),
        "\n".repeat(many),
        " \t".repeat(many),
        "\u{feff}".repeat(many),
        "#".repeat(many),
        "- ".repeat(many),
        "1. ".repeat(many),
        "> ".repeat(many),
        "[^a]".repeat(many),
        "![".repeat(many),
        "\\".repeat(many),
        "&".repeat(many),
        "~".repeat(many),
        "---\n".repeat(many),
        "```\n".repeat(many),
        "a\n===\n".repeat(many / 5),
        (0..many / 5)
            .map(|number| format!("[n{number}]: /a{number}\n"))
            .collect(),
        (0..many / 5)
            .map(|number| format!("[n{number}]: /a\n[n{number}]: /b\n"))
            .collect(),
        (0..many / 5)
            .map(|number| format!("x[^f{number}] [u{number}]\n\n[^f{number}]: note\n\n"))
            .collect(),
    ];
    for text in texts {
        check_blocks(&text);
    }
}

/// Protects T9 for the difference and the merge: two texts of many lines that share none, or
/// only lines that repeat, are compared and merged, and the difference gives the second.
#[test]
fn texts_built_to_be_hard_to_compare_are_compared() {
    let old: String = (0..30_000)
        .map(|number| format!("old {number}\n"))
        .collect();
    let new: String = (0..30_000)
        .map(|number| format!("new {number}\n"))
        .collect();
    assert_eq!(difference(&old, &new).len(), 1);
    the_difference_gives_the_new_text(&old, &new);
    let repeats = "a\n\nb\n\n".repeat(10_000);
    let turned = "b\n\na\n\nc\n\n".repeat(10_000);
    the_difference_gives_the_new_text(&repeats, &turned);
    // Every second line is in both, the others are not: thousands of replacements.
    let half: String = (0..30_000)
        .map(|number| {
            if number % 2 == 0 {
                format!("old {number}\n")
            } else {
                format!("x {number}\n")
            }
        })
        .collect();
    assert_eq!(difference(&old, &half).len(), 15_000);
    the_difference_gives_the_new_text(&old, &half);
    let merged = merge(&old, &new, &half);
    assert!(!merged.conflicts.is_empty());
    assert_eq!(merge(&repeats, &turned, &repeats).text, turned);
}

/// The pair of finding 2 of the review of 0.1.2. For `k` from 1 to `count`, the old text is
/// the three lines `p`, `u<k+1>`, `u<k>`; the new text is the same with `q` in place of `p`.
/// Every search of such a pair matches the two lines that appear once, at its two ends, and
/// leaves nearly all of the stretch to be searched again.
fn a_pair_that_is_searched_again_and_again(count: usize) -> (String, String) {
    let text = |first: &str| -> String {
        (1..=count)
            .map(|k| format!("{first}\nu{}\nu{k}\n", k + 1))
            .collect()
    };
    (text("p"), text("q"))
}

/// Protects T9 (finding 2 of the review of 0.1.2): the work of a difference grows with the
/// size of the texts and not with its square. No test can hold a time, so the lines that are
/// searched are counted: on a pair of 48,000 lines each, built to be searched again and again,
/// they stay within the limit of the specification. The difference still gives the new text,
/// and a merge of such texts loses nothing.
#[test]
fn the_work_of_a_difference_does_not_grow_with_the_square_of_the_texts() {
    let (old, new) = a_pair_that_is_searched_again_and_again(16_000);
    let (replacements, searched) = difference_and_its_work(&old, &new);
    assert_eq!(searched.lines, 96_000);
    assert!(
        searched.lines_searched <= DIFFERENCE_SEARCH_LIMIT * searched.lines,
        "{} lines were searched in texts of {} lines: {} times as many",
        searched.lines_searched,
        searched.lines,
        searched.lines_searched / searched.lines
    );
    // The search went on until the limit and not past it, and what it left is replacements.
    assert!(searched.lines_searched > (DIFFERENCE_SEARCH_LIMIT - 1) * searched.lines);
    assert!(!replacements.is_empty());
    the_difference_gives_the_new_text(&old, &new);
    the_difference_gives_the_new_text(&new, &old);

    // Merged with a third text, such a pair gives conflicts and loses nothing of either side.
    let outside = old.replacen("u7\n", "u7 changed outside\n", 1);
    conflicts_are_where_outsides_text_stands(&old, &new, &outside);
    assert!(
        merge(&old, &new, &outside)
            .text
            .contains("u7 changed outside\n")
    );
    merging_with_an_unchanged_side_gives_the_other(&old, &new);
}

/// Protects T9 and the codes of a file that is no document: zero bytes are a document; bytes
/// that are not UTF-8, a NUL, a picture, and UTF-16 text are not.
#[test]
fn files_that_are_not_text_are_said_to_be_so() {
    assert!(Document::from_bytes(Vec::new()).is_ok());
    let png = [
        0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d,
    ];
    let utf16: Vec<u8> = "# Title\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let with_mark: Vec<u8> = [0xff, 0xfe].into_iter().chain(utf16.clone()).collect();
    for bytes in [
        &png[..],
        &utf16,
        &with_mark,
        &[0x80],
        &[b'a', 0, b'b'],
        &[0xf0, 0x9f, 0xa6],
    ] {
        let error = Document::from_bytes(bytes.to_vec()).expect_err("no document");
        assert_eq!(error, DocumentError::NotText, "{bytes:?}");
        assert_eq!(error.code(), "not_a_text_document");
    }
}

/// Protects T9 at the limit of size: one line of 50 MB is a document that is parsed, measured
/// and edited at both ends; one byte more is refused with the numbers.
#[test]
#[ignore = "slow"]
fn one_line_of_fifty_megabytes_is_a_document() {
    let line = "a🦌 ".repeat(SIZE_LIMIT / 6);
    let mut bytes = line.into_bytes();
    bytes.resize(SIZE_LIMIT, b'a');
    let text = String::from_utf8(bytes.clone()).expect("text");
    let mut document = Document::from_bytes(bytes.clone()).expect("a document at the limit");
    assert_eq!(check_blocks(&text), 1);
    assert!(!document.found().last_line_ends);
    check_operation(&mut document, &text, 0..1, "");
    check_operation(&mut document, &text, text.len() - 1..text.len(), "");
    let error = document
        .apply(&handbuck_core::document::Operation {
            replacement: handbuck_core::document::Replacement {
                range: 0..0,
                text: "b".to_string(),
            },
            author: handbuck_core::document::Author::You,
            revision: document.revision(),
        })
        .expect_err("past the limit");
    assert_eq!(error.code(), "document_too_large");

    bytes.push(b'a');
    assert_eq!(
        Document::from_bytes(bytes).expect_err("too large"),
        DocumentError::TooLarge {
            size: SIZE_LIMIT + 1,
            limit: SIZE_LIMIT
        }
    );
}

/// Protects T9 at the limit of size with many lines: a document of 50 MB of short lines is
/// parsed, and its blocks and gaps are the text.
#[test]
#[ignore = "slow"]
fn fifty_megabytes_of_short_lines_are_parsed() {
    let mut text = String::with_capacity(SIZE_LIMIT);
    let mut number = 0;
    while text.len() + 40 < SIZE_LIMIT {
        text.push_str(&format!("line {number} of a paragraph\n"));
        if number % 5 == 4 {
            text.push('\n');
        }
        number += 1;
    }
    assert!(Document::from_bytes(text.clone().into_bytes()).is_ok());
    assert!(check_blocks(&text) > 300_000);
}
