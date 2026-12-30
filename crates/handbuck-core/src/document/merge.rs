//! The three-way merge of a save that finds the file changed. See "Merging" in
//! `docs/spec/document-model.md`.

use std::ops::Range;

use super::blocks::{Block, parse};
use super::difference::difference_by_lines;
use super::operation::Replacement;

/// A part of the merged text where the two sides changed the same thing in different ways.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// Where outside's result stands in the merged text, in bytes. Empty when outside removed
    /// it all.
    pub range: Range<usize>,
    /// What inside made of the same part of the base.
    pub inside: String,
}

/// What merging gives: one text, and the conflicts in it in ascending order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub text: String,
    pub conflicts: Vec<Conflict>,
}

/// Whether a line holds nothing but spaces and tabs.
fn is_blank(line: &str) -> bool {
    line.chars()
        .all(|character| matches!(character, ' ' | '\t'))
}

/// Whether whole lines that are put in start with a blank line.
fn starts_with_a_blank_line(text: &str) -> bool {
    text.split(['\n', '\r']).next().is_none_or(is_blank)
}

/// Whether whole lines that are put in end with a blank line. A last line without a line
/// ending runs into what follows it, so it is not one.
fn ends_with_a_blank_line(text: &str) -> bool {
    let without_ending = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix(['\n', '\r']));
    without_ending.is_some_and(|text| text.rsplit(['\n', '\r']).next().is_none_or(is_blank))
}

/// The regions of a base: its gaps and its top-level blocks in turn. Gap `n` is region `2n`
/// and block `n` is region `2n + 1`, so the regions are in the order of the text.
struct Regions<'a> {
    blocks: &'a [Block],
    length: usize,
}

impl Regions<'_> {
    fn range(&self, region: usize) -> Range<usize> {
        let block = region / 2;
        if region % 2 == 1 {
            return self.blocks[block].range.clone();
        }
        let start = block
            .checked_sub(1)
            .map_or(0, |before| self.blocks[before].range.end);
        let end = self
            .blocks
            .get(block)
            .map_or(self.length, |after| after.range.start);
        start..end
    }

    /// The region that holds the byte at `at`.
    fn of_byte(&self, at: usize) -> usize {
        let block = self.blocks.partition_point(|block| block.range.end <= at);
        match self.blocks.get(block) {
            Some(found) if found.range.start <= at => 2 * block + 1,
            _ => 2 * block,
        }
    }

    /// The regions a replacement by whole lines claims, as the first and the last of them.
    fn claimed_by(&self, replacement: &Replacement) -> (usize, usize) {
        let range = &replacement.range;
        if !range.is_empty() {
            return (self.of_byte(range.start), self.of_byte(range.end - 1));
        }
        // An insertion between two lines. Inside a block it claims the block.
        let at = range.start;
        let block = self.blocks.partition_point(|block| block.range.end <= at);
        if self
            .blocks
            .get(block)
            .is_some_and(|found| found.range.start < at)
        {
            return (2 * block + 1, 2 * block + 1);
        }
        // At the edge of a block or in a gap it claims the gap, unless its lines would run
        // into a block: into the block that ends here when its first line is not blank, into
        // the block that starts here when its last line is not blank. It then claims that
        // block, or both.
        let gap = 2 * block;
        let runs_into_before = block > 0
            && self.blocks[block - 1].range.end == at
            && !starts_with_a_blank_line(&replacement.text);
        let runs_into_after = self
            .blocks
            .get(block)
            .is_some_and(|found| found.range.start == at)
            && !ends_with_a_blank_line(&replacement.text);
        match (runs_into_before, runs_into_after) {
            (false, false) => (gap, gap),
            (true, false) => (gap - 1, gap - 1),
            (false, true) => (gap + 1, gap + 1),
            (true, true) => (gap - 1, gap + 1),
        }
    }
}

/// A part of the base with the replacements of one side applied.
fn with_replacements(base: &str, part: &Range<usize>, replacements: &[&Replacement]) -> String {
    let mut text = String::new();
    let mut at = part.start;
    for replacement in replacements {
        text.push_str(&base[at..replacement.range.start]);
        text.push_str(&replacement.text);
        at = replacement.range.end;
    }
    text.push_str(&base[at..part.end]);
    text
}

/// Merges two sides that both started from `base`: `inside` is the app's text, `outside` the
/// file's. Where they conflict, the merged text keeps outside's.
pub fn merge(base: &str, inside: &str, outside: &str) -> Merged {
    let parsed = parse(base);
    let regions = Regions {
        blocks: &parsed.blocks,
        length: base.len(),
    };
    let from_inside = difference_by_lines(base, inside);
    let from_outside = difference_by_lines(base, outside);
    // Every replacement with what it claims and whether it is inside's.
    let mut claims: Vec<((usize, usize), bool, &Replacement)> = from_inside
        .iter()
        .map(|replacement| (regions.claimed_by(replacement), true, replacement))
        .chain(
            from_outside
                .iter()
                .map(|replacement| (regions.claimed_by(replacement), false, replacement)),
        )
        .collect();
    claims.sort_by_key(|(claim, is_inside, replacement)| {
        (*claim, replacement.range.start, *is_inside)
    });

    let mut merged = Merged {
        text: String::with_capacity(inside.len().max(outside.len())),
        conflicts: Vec::new(),
    };
    let mut at = 0;
    let mut next = 0;
    while next < claims.len() {
        // A group: every replacement that claims a region in common with one already in it.
        let ((first, mut last), ..) = claims[next];
        let mut end = next + 1;
        while end < claims.len() && claims[end].0.0 <= last {
            last = last.max(claims[end].0.1);
            end += 1;
        }
        let part = regions.range(first).start..regions.range(last).end;
        let of_side = |wanted: bool| -> Vec<&Replacement> {
            let mut side: Vec<&Replacement> = claims[next..end]
                .iter()
                .filter(|(_, is_inside, _)| *is_inside == wanted)
                .map(|(_, _, replacement)| *replacement)
                .collect();
            side.sort_by_key(|replacement| replacement.range.start);
            side
        };
        let (inside_changed, outside_changed) = (of_side(true), of_side(false));
        let inside_result = with_replacements(base, &part, &inside_changed);
        let outside_result = with_replacements(base, &part, &outside_changed);

        merged.text.push_str(&base[at..part.start]);
        at = part.end;
        next = end;
        if outside_changed.is_empty() || inside_result == outside_result {
            merged.text.push_str(&inside_result);
        } else if inside_changed.is_empty() {
            merged.text.push_str(&outside_result);
        } else {
            let start = merged.text.len();
            merged.text.push_str(&outside_result);
            merged.conflicts.push(Conflict {
                range: start..merged.text.len(),
                inside: inside_result,
            });
        }
    }
    merged.text.push_str(&base[at..]);
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Merges without a conflict, or fails.
    fn merged(base: &str, inside: &str, outside: &str) -> String {
        let merged = merge(base, inside, outside);
        assert_eq!(
            merged.conflicts,
            Vec::new(),
            "{base:?} {inside:?} {outside:?}"
        );
        merged.text
    }

    /// Merges, and gives the merged text with each conflict as (outside's text in the merged
    /// text, inside's text).
    fn with_conflicts(base: &str, inside: &str, outside: &str) -> (String, Vec<(String, String)>) {
        let merged = merge(base, inside, outside);
        let conflicts = merged
            .conflicts
            .iter()
            .map(|conflict| {
                (
                    merged.text[conflict.range.clone()].to_string(),
                    conflict.inside.clone(),
                )
            })
            .collect();
        (merged.text, conflicts)
    }

    fn pair(outside: &str, inside: &str) -> (String, String) {
        (outside.to_string(), inside.to_string())
    }

    const BASE: &str = "# Title\n\nfirst\n\nsecond\n\nthird\n";

    /// Protects T4: two sides that changed different blocks both survive, in a file with any
    /// kind of line ending.
    #[test]
    fn changes_to_different_blocks_both_survive() {
        assert_eq!(
            merged(
                BASE,
                "# Title\n\nFIRST\n\nsecond\n\nthird\n",
                "# Title\n\nfirst\n\nsecond\n\nTHIRD\n"
            ),
            "# Title\n\nFIRST\n\nsecond\n\nTHIRD\n"
        );
        // Neighbours, with one blank line between them.
        assert_eq!(
            merged(
                BASE,
                "# Title\n\nFIRST\n\nsecond\n\nthird\n",
                "# Title\n\nfirst\n\nSECOND\n\nthird\n"
            ),
            "# Title\n\nFIRST\n\nSECOND\n\nthird\n"
        );
        let windows = |text: &str| text.replace('\n', "\r\n");
        assert_eq!(
            merged(
                &windows(BASE),
                &windows("# Title\n\nFIRST\n\nsecond\n\nthird\n"),
                &windows("# The title\n\nfirst\n\nsecond\n\nthird\n\nfourth\n")
            ),
            windows("# The title\n\nFIRST\n\nsecond\n\nthird\n\nfourth\n")
        );
    }

    /// Protects T4: two different changes to the same block are a conflict for that block
    /// only. The merged text keeps the outside change, and the conflict holds inside's.
    #[test]
    fn two_changes_to_one_block_are_a_conflict_for_that_block() {
        let (text, conflicts) = with_conflicts(
            BASE,
            "# Title\n\nfirst, inside\n\nsecond\n\nTHIRD\n",
            "# Title\n\nfirst, outside\n\nSECOND\n\nthird\n",
        );
        assert_eq!(text, "# Title\n\nfirst, outside\n\nSECOND\n\nTHIRD\n");
        assert_eq!(conflicts, vec![pair("first, outside\n", "first, inside\n")]);
    }

    /// Protects the merge of what is equal: the same change on both sides is no conflict, a
    /// side that changed nothing gives the other side, and three equal texts give that text.
    #[test]
    fn equal_changes_and_unchanged_sides_are_no_conflict() {
        let changed = "# Title\n\nfirst!\n\nthird\n\nfourth\n";
        assert_eq!(merged(BASE, changed, changed), changed);
        assert_eq!(merged(BASE, BASE, changed), changed);
        assert_eq!(merged(BASE, changed, BASE), changed);
        assert_eq!(merged(BASE, BASE, BASE), BASE);
        assert_eq!(merged("", "", ""), "");
        assert_eq!(merged("", "a\n", "a\n"), "a\n");
        // Both sides remove the same blank line. It is removed once.
        assert_eq!(merged("A\n\n\nB\n", "A\n\nB\n", "A\n\nB\n"), "A\n\nB\n");
    }

    /// Protects the rule for what a replacement claims: a new block before a block claims the
    /// gap and not the block, so it does not conflict with an edit to that block.
    #[test]
    fn a_new_block_does_not_conflict_with_an_edit_to_its_neighbour() {
        assert_eq!(
            merged("A\n\nB\n", "A\n\nX\n\nB\n", "A\n\nB2\n"),
            "A\n\nX\n\nB2\n"
        );
        assert_eq!(
            merged("A\n\nB\n", "A2\n\nB\n", "A\n\nX\n\nB\n"),
            "A2\n\nX\n\nB\n"
        );
        assert_eq!(
            merged("A\n\nB\n", "A\n\nB\n\nX\n", "A\n\nB2\n"),
            "A\n\nB2\n\nX\n"
        );
        // One side removes a block, the other edits the next one.
        assert_eq!(
            merged("A\n\nB\n\nC\n", "A\n\nC\n", "A\n\nB\n\nC2\n"),
            "A\n\nC2\n"
        );
        assert_eq!(
            merged("A\n\nB\n\nC\n", "A2\n\nB\n\nC\n", "A\n\nC\n"),
            "A2\n\nC\n"
        );
    }

    /// Protects T4: a line put directly above or below a paragraph becomes part of it, so it
    /// is a change to that block and conflicts with another change to it.
    #[test]
    fn a_line_that_runs_into_a_block_is_a_change_to_that_block() {
        let (text, conflicts) = with_conflicts("A\n\nB\n", "A\n\nabove\nB\n", "A\n\nB2\n");
        assert_eq!(text, "A\n\nB2\n");
        assert_eq!(conflicts, vec![pair("B2\n", "above\nB\n")]);

        let (text, conflicts) = with_conflicts("A\n\nB\n", "A2\n\nB\n", "A\nbelow\n\nB\n");
        assert_eq!(text, "A\nbelow\n\nB\n");
        assert_eq!(conflicts, vec![pair("A\nbelow\n", "A2\n")]);

        // At the end of a text whose last line has no ending.
        let (_, conflicts) = with_conflicts("A", "A2", "A\nbelow");
        assert_eq!(conflicts.len(), 1);
    }

    /// Protects T4 (finding 4 of the review of 0.1.2): a line put between two blocks that
    /// touch runs into both, so it is a change to both, and conflicts with a change to either.
    #[test]
    fn a_line_between_two_blocks_that_touch_is_a_change_to_both() {
        let (base, inside) = ("# h\npara\n", "# h\nline\npara\n");
        let (text, conflicts) = with_conflicts(base, inside, "# h\npara changed\n");
        assert_eq!(text, "# h\npara changed\n");
        assert_eq!(
            conflicts,
            vec![pair("# h\npara changed\n", "# h\nline\npara\n")]
        );
        let (text, conflicts) = with_conflicts(base, inside, "# changed\npara\n");
        assert_eq!(text, "# changed\npara\n");
        assert_eq!(
            conflicts,
            vec![pair("# changed\npara\n", "# h\nline\npara\n")]
        );
    }

    /// Protects T4 (finding 4 of the review of 0.1.2): with Windows line endings, and with a
    /// `\r` alone, a line put directly above or below a block is a change to that block, as it
    /// is with `\n`.
    #[test]
    fn a_line_that_runs_into_a_block_is_a_change_to_it_with_every_line_ending() {
        for ending in ["\r\n", "\r", "\n"] {
            let with = |text: &str| text.replace('\n', ending);
            let (text, conflicts) = with_conflicts(
                &with("A\n\nB\n"),
                &with("A\n\nabove\nB\n"),
                &with("A\n\nB2\n"),
            );
            assert_eq!(text, with("A\n\nB2\n"), "{ending:?}");
            assert_eq!(
                conflicts,
                vec![pair(&with("B2\n"), &with("above\nB\n"))],
                "{ending:?}"
            );

            let (text, conflicts) = with_conflicts(
                &with("A\n\nB\n"),
                &with("A2\n\nB\n"),
                &with("A\nbelow\n\nB\n"),
            );
            assert_eq!(text, with("A\nbelow\n\nB\n"), "{ending:?}");
            assert_eq!(
                conflicts,
                vec![pair(&with("A\nbelow\n"), &with("A2\n"))],
                "{ending:?}"
            );
        }
    }

    /// Protects the owner's decision of 2026-12-29 in the merge: a change that runs across
    /// several blocks conflicts with a change to one of them, and the conflict covers them all.
    #[test]
    fn a_change_across_blocks_conflicts_for_every_block_it_touches() {
        // Inside deletes from the middle of "first" into the middle of "second".
        let (text, conflicts) = with_conflicts(
            BASE,
            "# Title\n\nfiond\n\nthird\n",
            "# Title\n\nfirst\n\nsecond, edited\n\nthird!\n",
        );
        assert_eq!(text, "# Title\n\nfirst\n\nsecond, edited\n\nthird!\n");
        assert_eq!(
            conflicts,
            vec![pair("first\n\nsecond, edited\n", "fiond\n")]
        );
    }

    /// Protects T4: a block that one side removed and the other changed is a conflict, with an
    /// empty range when it is outside that removed it.
    #[test]
    fn removing_a_block_the_other_side_changed_is_a_conflict() {
        let (text, conflicts) = with_conflicts("A\n\nB\n\nC\n", "A\n\nB2\n\nC\n", "A\n\nC\n");
        assert_eq!(text, "A\n\nC\n");
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].0, "");
        assert!(conflicts[0].1.contains("B2"), "{conflicts:?}");

        let (text, conflicts) = with_conflicts("A\n\nB\n\nC\n", "A\n\nC\n", "A\n\nB2\n\nC\n");
        assert_eq!(text, "A\n\nB2\n\nC\n");
        assert_eq!(conflicts.len(), 1);
        assert!(conflicts[0].0.contains("B2"), "{conflicts:?}");
    }

    /// Protects the rule for a gap: two different insertions into the same gap are a conflict,
    /// two equal ones are not, and a change inside a gap meets an insertion into it.
    #[test]
    fn two_different_insertions_into_one_gap_are_a_conflict() {
        let (text, conflicts) = with_conflicts("A\n", "A\n\nfrom inside\n", "A\n\nfrom outside\n");
        assert_eq!(text, "A\n\nfrom outside\n");
        assert_eq!(conflicts.len(), 1);
        assert!(conflicts[0].1.contains("from inside"));
        assert!(conflicts[0].0.contains("from outside"));

        assert_eq!(
            merged("A\n\nB\n", "A\n\nX\n\nB\n", "A\n\nX\n\nB\n"),
            "A\n\nX\n\nB\n"
        );

        // Inside joins the two paragraphs; outside puts a paragraph between them.
        let (text, conflicts) = with_conflicts("A\n\nB\n", "A B\n", "A\n\nX\n\nB\n");
        assert_eq!(text, "A\n\nX\n\nB\n");
        assert_eq!(conflicts.len(), 1);
    }

    /// Protects the ranges of conflicts: with several, each range is where outside's text
    /// stands in the merged text, in ascending order.
    #[test]
    fn several_conflicts_are_each_where_outsides_text_stands() {
        let (text, conflicts) = with_conflicts(
            BASE,
            "# Inside\n\nfirst\n\nsecond\n\nthird, inside\n",
            "# Outside title\n\nfirst\n\nsecond\n\nthird, outside\n",
        );
        assert_eq!(
            text,
            "# Outside title\n\nfirst\n\nsecond\n\nthird, outside\n"
        );
        assert_eq!(
            conflicts,
            vec![
                pair("# Outside title\n", "# Inside\n"),
                pair("third, outside\n", "third, inside\n")
            ]
        );
    }
}
