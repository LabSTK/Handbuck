//! The difference between two texts, as replacements against the first. See "The difference
//! between two texts" in `docs/spec/document-model.md`.

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;

use super::DIFFERENCE_SEARCH_LIMIT;
use super::operation::Replacement;
use super::order::longest_rising;
use super::positions::after_line_ending;

/// A text cut into lines, each with its line ending.
struct Lines<'a> {
    lines: Vec<&'a str>,
    /// The byte offset at which each line starts, and after the last the length of the text.
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn of(text: &'a str) -> Self {
        let bytes = text.as_bytes();
        let mut lines = Vec::new();
        let mut starts = vec![0];
        let mut at = 0;
        while at < bytes.len() {
            let next = after_line_ending(bytes, at).unwrap_or(bytes.len());
            lines.push(&text[at..next]);
            starts.push(next);
            at = next;
        }
        Self { lines, starts }
    }
}

/// A stretch of lines of the old text and the stretch of the new text that stands for it.
type Stretch = (Range<usize>, Range<usize>);

/// What finding a difference cost. No test can hold a time, so the work is held by this count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Searched {
    /// The lines of both texts together.
    pub lines: usize,
    /// The lines of every stretch that was searched for candidates, in both texts, added up.
    pub lines_searched: usize,
}

/// The stretches of lines that differ, in ascending order, and how many lines were searched
/// to find them. Steps 2 to 4 of the specification.
fn stretches_that_differ(old: &[&str], new: &[&str]) -> (Vec<Stretch>, usize) {
    // Searching is what costs. It is held to a multiple of the lines of both texts, so that
    // the work grows with the size of the texts and not with its square.
    let may_search = DIFFERENCE_SEARCH_LIMIT.saturating_mul(old.len() + new.len());
    let mut searched = 0usize;
    let mut differ: Vec<Stretch> = Vec::new();
    // In turn: every stretch that the whole texts leave, then every stretch those leave.
    let mut waiting: VecDeque<Stretch> = VecDeque::from([(0..old.len(), 0..new.len())]);
    while let Some((mut in_old, mut in_new)) = waiting.pop_front() {
        // 2. Lines that are equal at the start, then at the end of what is left.
        while !in_old.is_empty() && !in_new.is_empty() && old[in_old.start] == new[in_new.start] {
            (in_old.start, in_new.start) = (in_old.start + 1, in_new.start + 1);
        }
        while !in_old.is_empty() && !in_new.is_empty() && old[in_old.end - 1] == new[in_new.end - 1]
        {
            (in_old.end, in_new.end) = (in_old.end - 1, in_new.end - 1);
        }
        if in_old.is_empty() && in_new.is_empty() {
            continue;
        }
        // 4. A stretch of one text only has no candidate: it is one replacement. So is a
        //    stretch that may not be searched any more.
        let lines = in_old.len() + in_new.len();
        if in_old.is_empty() || in_new.is_empty() || searched + lines > may_search {
            differ.push((in_old, in_new));
            continue;
        }
        searched += lines;
        // 3. Lines that appear exactly once in each stretch and are equal.
        let mut seen: BTreeMap<&str, [(usize, usize); 2]> = BTreeMap::new();
        for at in in_old.clone() {
            let entry = seen.entry(old[at]).or_default();
            entry[0] = (entry[0].0 + 1, at);
        }
        for at in in_new.clone() {
            if let Some(entry) = seen.get_mut(new[at]) {
                entry[1] = (entry[1].0 + 1, at);
            }
        }
        let mut candidates: Vec<(usize, usize)> = seen
            .values()
            .filter(|[in_old, in_new]| in_old.0 == 1 && in_new.0 == 1)
            .map(|[in_old, in_new]| (in_old.1, in_new.1))
            .collect();
        if candidates.is_empty() {
            // 4. A stretch with no candidate is one replacement.
            differ.push((in_old, in_new));
            continue;
        }
        candidates.sort_unstable();
        let places: Vec<usize> = candidates.iter().map(|(_, in_new)| *in_new).collect();
        let (mut old_at, mut new_at) = (in_old.start, in_new.start);
        for place in longest_rising(&places) {
            let (matched_old, matched_new) = candidates[place];
            waiting.push_back((old_at..matched_old, new_at..matched_new));
            (old_at, new_at) = (matched_old + 1, matched_new + 1);
        }
        waiting.push_back((old_at..in_old.end, new_at..in_new.end));
    }
    differ.sort_unstable_by_key(|(in_old, in_new)| (in_old.start, in_new.start));
    (differ, searched)
}

/// How many bytes two texts have in common at their start, cut back to a character boundary.
fn common_start(old: &str, new: &str) -> usize {
    let mut common = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(old, new)| old == new)
        .count();
    while !old.is_char_boundary(common) {
        common -= 1;
    }
    common
}

/// How many bytes two texts have in common at their end, cut back to a character boundary.
fn common_end(old: &str, new: &str) -> usize {
    let mut common = old
        .bytes()
        .rev()
        .zip(new.bytes().rev())
        .take_while(|(old, new)| old == new)
        .count();
    while !old.is_char_boundary(old.len() - common) {
        common -= 1;
    }
    common
}

/// The difference by whole lines, before any replacement is narrowed: each replaces a stretch
/// of lines of `old`, or stands between two lines, and its text is whole lines of `new`.
pub(crate) fn difference_by_lines(old: &str, new: &str) -> Vec<Replacement> {
    by_lines(old, new).0
}

fn by_lines(old: &str, new: &str) -> (Vec<Replacement>, Searched) {
    let (old_lines, new_lines) = (Lines::of(old), Lines::of(new));
    let lines = old_lines.lines.len() + new_lines.lines.len();
    if old == new {
        let nothing = Searched {
            lines,
            lines_searched: 0,
        };
        return (Vec::new(), nothing);
    }
    let (stretches, lines_searched) = stretches_that_differ(&old_lines.lines, &new_lines.lines);
    let replacements = stretches
        .into_iter()
        .map(|(in_old, in_new)| Replacement {
            range: old_lines.starts[in_old.start]..old_lines.starts[in_old.end],
            text: new[new_lines.starts[in_new.start]..new_lines.starts[in_new.end]].to_string(),
        })
        .collect();
    let searched = Searched {
        lines,
        lines_searched,
    };
    (replacements, searched)
}

/// The replacements that turn `old` into `new`: in ascending order, not overlapping or
/// touching, between characters. Applied to `old` they give `new`, byte for byte.
pub fn difference(old: &str, new: &str) -> Vec<Replacement> {
    difference_and_its_work(old, new).0
}

/// The difference of two texts, and what finding it cost.
pub fn difference_and_its_work(old: &str, new: &str) -> (Vec<Replacement>, Searched) {
    let (by_lines, searched) = by_lines(old, new);
    let replacements = by_lines
        .into_iter()
        .filter_map(|Replacement { range, text }| {
            // 5. Narrowed by what is in common at the start, then at the end of what is left.
            let start = common_start(&old[range.clone()], &text);
            let end = common_end(&old[range.start + start..range.end], &text[start..]);
            let range = range.start + start..range.end - end;
            let text = &text[start..text.len() - end];
            (!range.is_empty() || !text.is_empty()).then(|| Replacement {
                range,
                text: text.to_string(),
            })
        })
        .collect();
    (replacements, searched)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Author, Document};

    fn replace(range: std::ops::Range<usize>, text: &str) -> Replacement {
        Replacement {
            range,
            text: text.to_string(),
        }
    }

    /// The difference of two texts, checked for its form and for giving the new text.
    fn checked(old: &str, new: &str) -> Vec<Replacement> {
        let replacements = difference(old, new);
        let mut after = None;
        for replacement in &replacements {
            assert!(
                after.is_none_or(|after| replacement.range.start > after),
                "{replacements:?} overlap, touch or are out of order"
            );
            assert!(
                !replacement.range.is_empty() || !replacement.text.is_empty(),
                "{replacements:?} holds one that changes nothing"
            );
            after = Some(replacement.range.end);
        }
        let mut document = Document::from_bytes(old.as_bytes().to_vec()).expect("a document");
        document
            .apply_difference(&replacements, Author::Outside)
            .expect("the difference applies");
        assert_eq!(
            document.text(),
            new,
            "{old:?} to {new:?} by {replacements:?}"
        );
        replacements
    }

    /// Protects the property of the brief on chosen pairs: the difference between two texts,
    /// applied to the first, gives the second. Two equal texts differ in nothing.
    #[test]
    fn the_difference_applied_to_the_old_text_gives_the_new_text() {
        let texts = [
            "",
            "a",
            "a\n",
            "a\r\n",
            "a\nb\nc\n",
            "a\r\nb\r\nc\r\n",
            "a\nb\r\nc",
            "\u{feff}a\nb\nc\n",
            "# T\n\npara 🦌 one\n\n- x\n- y\n",
            "# T\n\npara 🦌e\u{301} two\n\n- x\n- z\n- y\n",
            "x\n\nx\n\nx\n",
            "x\n\ny\n\nx\n\nx\n",
            "\n\n\n",
            "one line without an ending",
        ];
        for old in texts {
            for new in texts {
                let replacements = checked(old, new);
                assert_eq!(replacements.is_empty(), old == new, "{old:?} to {new:?}");
            }
        }
    }

    /// Protects where a replacement lands, which the merge relies on: a new paragraph between
    /// two others is an insertion just before the later one.
    #[test]
    fn a_new_paragraph_is_an_insertion_before_the_next_one() {
        assert_eq!(
            checked("A\n\nB\n", "A\n\nX\n\nB\n"),
            vec![replace(3..3, "X\n\n")]
        );
        assert_eq!(
            checked("A\n\nB\n", "A\n\nB\n\nX\n"),
            vec![replace(5..5, "\nX\n")]
        );
        assert_eq!(
            checked("A\n\nB\n", "X\n\nA\n\nB\n"),
            vec![replace(0..0, "X\n\n")]
        );
        assert_eq!(
            checked("A\n\nB\n\nC\n", "A\n\nC\n"),
            vec![replace(3..6, "")]
        );
    }

    /// Protects the narrowing of a replacement: a fixed typo is the letters that differ, the
    /// common start is taken before the common end, and a character is never split.
    #[test]
    fn a_replacement_is_narrowed_to_the_characters_that_differ() {
        assert_eq!(
            checked("hello world\n", "hello wurld\n"),
            vec![replace(7..8, "u")]
        );
        assert_eq!(checked("aa", "a"), vec![replace(1..2, "")]);
        assert_eq!(checked("a", "aa"), vec![replace(1..1, "a")]);
        // "é" and "è" share their first byte. The replacement is the whole character.
        assert_eq!(checked("xéy\n", "xèy\n"), vec![replace(1..3, "è")]);
        // The deer and the dog share three bytes at the start.
        assert_eq!(checked("a🦌b", "a🐕b"), vec![replace(1..5, "🐕")]);
        // "é" and "©" share their last byte (finding 4 of the review of 0.1.2). The end that
        // two texts share is not cut inside a character either.
        assert_eq!(checked("xé\n", "x©\n"), vec![replace(1..3, "©")]);
        assert_eq!(checked("xé", "x©"), vec![replace(1..3, "©")]);
        // A line ending that changes is the difference; the line's words are not.
        assert_eq!(checked("a\nb\n", "a\r\nb\n"), vec![replace(1..1, "\r")]);
    }

    /// Protects the difference on a text of many lines: changes far apart are replacements of
    /// their own, each narrowed, and the lines between them are left alone.
    #[test]
    fn changes_far_apart_are_replacements_of_their_own() {
        let line = |number: usize| format!("line {number} of the text\n");
        let old: String = (0..5000).map(line).collect();
        let new: String = (0..5000)
            .map(|number| {
                if number % 100 == 50 {
                    format!("line {number} of the TEXT\n")
                } else {
                    line(number)
                }
            })
            .collect();
        let replacements = checked(&old, &new);
        assert_eq!(replacements.len(), 50);
        assert!(
            replacements
                .iter()
                .all(|one| one.text == "TEXT" && one.range.len() == 4)
        );
        // Such a difference is one search of both texts and fifty of one line each: far from
        // the limit of sixteen times their lines.
        let (_, searched) = difference_and_its_work(&old, &new);
        assert_eq!(searched.lines, 10_000);
        assert!(searched.lines_searched <= searched.lines + 100);
        // Two equal texts are not searched at all.
        let nothing = Searched {
            lines: 10_000,
            lines_searched: 0,
        };
        assert_eq!(difference_and_its_work(&old, &old), (Vec::new(), nothing));
    }

    /// The pair of finding 2 of the review of 0.1.2: `count` times the three lines `p`,
    /// `u<k+1>`, `u<k>`, and the same with `q` in place of `p`. Every search matches the two
    /// lines that appear once, at its two ends, and leaves the rest to be searched again.
    fn searched_again_and_again(count: usize) -> (String, String) {
        let text = |first: &str| -> String {
            (1..=count)
                .map(|k| format!("{first}\nu{}\nu{k}\n", k + 1))
                .collect()
        };
        (text("p"), text("q"))
    }

    /// Protects T9 (finding 2 of the review of 0.1.2) and step 4 of the specification: the
    /// lines of every search are counted, and a stretch that would take the count past sixteen
    /// times the lines of both texts is not searched: it is one replacement.
    #[test]
    fn a_stretch_that_may_not_be_searched_any_more_is_one_replacement() {
        assert_eq!(DIFFERENCE_SEARCH_LIMIT, 16);
        let letter = |one: &Replacement| one.range.len() == 1 && one.text == "q";

        // Sixty times three lines are searched to the end: thirty searches of what the one
        // before left, and beside each two searches of one line. Every `p` is found by itself.
        let (old, new) = searched_again_and_again(60);
        let (replacements, searched) = difference_and_its_work(&old, &new);
        assert_eq!(searched.lines, 360);
        assert_eq!(searched.lines_searched, 5580);
        assert!(searched.lines_searched <= 16 * 360);
        assert_eq!(replacements.len(), 60);
        assert!(replacements.iter().all(letter));
        checked(&old, &new);

        // A hundred times three lines would be searched for 15,300 lines; 9,600 are allowed.
        // The searches from both ends inwards stop at 9,348, and the middle that is left is
        // one replacement, between the letters that were found before it.
        let (old, new) = searched_again_and_again(100);
        let (replacements, searched) = difference_and_its_work(&old, &new);
        assert_eq!(searched.lines, 600);
        assert_eq!(searched.lines_searched, 9348);
        assert!(searched.lines_searched <= 16 * 600);
        let left: Vec<usize> = (0..replacements.len())
            .filter(|at| !letter(&replacements[*at]))
            .collect();
        assert_eq!(left, vec![replacements.len() / 2]);
        assert_eq!(replacements.len(), 39);
        assert!(replacements[19].range.len() > 600);
        checked(&old, &new);
    }

    /// Protects T9: two large texts with nothing in common are one replacement, found without
    /// comparing every line with every line.
    #[test]
    fn two_texts_with_nothing_in_common_are_one_replacement() {
        let old: String = (0..20_000)
            .map(|number| format!("old {number}\n"))
            .collect();
        let new: String = (0..20_000)
            .map(|number| format!("new {number}\n"))
            .collect();
        let replacements = checked(&old, &new);
        assert_eq!(replacements.len(), 1);
        // Lines that repeat are no help either: every line appears many times in both.
        let old = "a\nb\n".repeat(10_000);
        let new = "b\na\nc\n".repeat(10_000);
        checked(&old, &new);
    }
}
