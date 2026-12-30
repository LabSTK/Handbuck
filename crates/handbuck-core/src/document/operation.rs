//! Operations: every change to a document is the replacement of a range of its text. See
//! "Operations" and "Revisions" in `docs/spec/document-model.md`.

use std::ops::Range;

use serde::Deserialize;

use super::positions::{Known, PositionError, bytes_to_units_from, units_in, units_to_bytes_from};
use super::text::Document;
use super::{OPERATIONS_REMEMBERED, SIZE_LIMIT};

/// This range of the text, and the text that takes its place. The range is in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub range: Range<usize>,
    pub text: String,
}

/// Who made a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Author {
    /// The person at this app.
    You,
    /// Anything but the app: an agent, another editor, a sync tool.
    Outside,
}

/// A replacement with who made it and which revision of the document it was made against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub replacement: Replacement,
    pub author: Author,
    pub revision: u64,
}

/// An operation as it crosses the `Bridge` and stands in a case file: its positions are in
/// UTF-16 code units of the text of the revision it was made against. They are numbers of 64
/// bits whatever the core counts in, so that both builds of the core read the same operations.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationInUnits {
    pub start: u64,
    pub end: u64,
    pub text: String,
    pub author: String,
    pub revision: u64,
}

/// Where an operation was applied: where its range started, how much it removed and how much
/// it put there. All three in one unit, bytes or UTF-16 code units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    pub start: usize,
    pub removed: usize,
    pub inserted: usize,
}

/// Why an operation was refused. The document is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationError {
    AuthorUnknown,
    RevisionUnknown,
    RevisionTooOld,
    Position(PositionError),
    OverlapsALaterChange,
    TextIsNotText,
    /// The document would be larger than the limit. Both numbers are in bytes.
    TooLarge {
        size: usize,
        limit: usize,
    },
}

impl OperationError {
    pub fn code(self) -> &'static str {
        match self {
            Self::AuthorUnknown => "author_unknown",
            Self::RevisionUnknown => "revision_unknown",
            Self::RevisionTooOld => "revision_too_old",
            Self::Position(error) => error.code(),
            Self::OverlapsALaterChange => "operation_overlaps_a_later_change",
            Self::TextIsNotText => "operation_text_is_not_text",
            Self::TooLarge { .. } => "document_too_large",
        }
    }
}

/// What applying an operation gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Where it was applied, in bytes of the text before: after moving, if it was moved.
    pub applied: Applied,
    /// The replacement that undoes it in the text as it is now.
    pub inverse: Replacement,
    /// The revision that applying produced.
    pub revision: u64,
}

/// Moves a range over one operation that was applied after the range was made. The range and
/// the operation are in the same unit. The rows are those of the table in the specification,
/// and the first that holds is taken.
///
/// It never wraps: where a sum is a number the core cannot hold, the answer is
/// `position_out_of_range`, never another place in the text.
pub fn moved_over(range: Range<usize>, applied: &Applied) -> Result<Range<usize>, OperationError> {
    let does_not_fit = OperationError::Position(PositionError::OutOfRange);
    if applied.removed == 0 && applied.inserted == 0 {
        return Ok(range);
    }
    if range.is_empty() && applied.removed == 0 && range.start == applied.start {
        let after = applied
            .start
            .checked_add(applied.inserted)
            .ok_or(does_not_fit)?;
        return Ok(after..after);
    }
    if range.end <= applied.start {
        return Ok(range);
    }
    // It starts at or after the end of what was replaced. That end is not computed: it need
    // not be a number the core can hold.
    if range.start >= applied.start && range.start - applied.start >= applied.removed {
        let moved = |at: usize| {
            at.checked_sub(applied.removed)
                .and_then(|at| at.checked_add(applied.inserted))
                .ok_or(does_not_fit)
        };
        return Ok(moved(range.start)?..moved(range.end)?);
    }
    Err(OperationError::OverlapsALaterChange)
}

/// A position of the core as a number of 64 bits. Where the core counts in more than 64 bits,
/// a position that does not fit is past every text, and so is the largest number of 64 bits.
fn in_64_bits(position: usize) -> u64 {
    u64::try_from(position).unwrap_or(u64::MAX)
}

/// Refuses a text that may not be put into a document.
fn check_text(text: &str) -> Result<(), OperationError> {
    if text.as_bytes().contains(&0) {
        return Err(OperationError::TextIsNotText);
    }
    Ok(())
}

impl Document {
    /// Moves a range that was made against `revision` over everything applied since. `units`
    /// says which of the two units the range is in. The range comes as numbers of 64 bits: it
    /// is judged before it becomes numbers of the core.
    fn moved_to_now(
        &self,
        start: u64,
        end: u64,
        revision: u64,
        units: bool,
    ) -> Result<Range<usize>, OperationError> {
        if revision > self.revision {
            return Err(OperationError::RevisionUnknown);
        }
        let behind = usize::try_from(self.revision - revision)
            .ok()
            .filter(|behind| *behind <= self.remembered.len())
            .ok_or(OperationError::RevisionTooOld)?;
        // No text is longer than the limit, in bytes or in units, so no revision holds a
        // position past it. Refused here, such a position is never moved, and what is moved
        // stays far from the largest number the core can hold.
        let in_a_text = |position: u64| {
            usize::try_from(position)
                .ok()
                .filter(|position| *position <= SIZE_LIMIT)
                .ok_or(OperationError::Position(PositionError::OutOfRange))
        };
        let mut range = in_a_text(start)?..in_a_text(end)?;
        if range.start > range.end {
            return Err(OperationError::Position(PositionError::OutOfRange));
        }
        for (in_bytes, in_units) in self.remembered.iter().skip(self.remembered.len() - behind) {
            range = moved_over(range, if units { in_units } else { in_bytes })?;
        }
        Ok(range)
    }

    /// Checks that a range in bytes lies in the text and between characters.
    fn check_range(&self, range: &Range<usize>) -> Result<(), OperationError> {
        if range.start > range.end || range.end > self.text.len() {
            return Err(OperationError::Position(PositionError::OutOfRange));
        }
        if !self.text.is_char_boundary(range.start) || !self.text.is_char_boundary(range.end) {
            return Err(OperationError::Position(PositionError::InsideACharacter));
        }
        Ok(())
    }

    fn check_size(&self, removed: usize, inserted: usize) -> Result<(), OperationError> {
        let size = self.text.len() - removed + inserted;
        if size > SIZE_LIMIT {
            return Err(OperationError::TooLarge {
                size,
                limit: SIZE_LIMIT,
            });
        }
        Ok(())
    }

    fn remember(&mut self, in_bytes: Applied, in_units: Applied) {
        if self.remembered.len() == OPERATIONS_REMEMBERED {
            self.remembered.pop_front();
        }
        self.remembered.push_back((in_bytes, in_units));
    }

    /// Replaces a range of the text as it is now. `start_in_units` is where the range starts
    /// in units, when the caller knows it.
    fn replace(
        &mut self,
        range: Range<usize>,
        text: &str,
        start_in_units: Option<usize>,
    ) -> Result<Change, OperationError> {
        self.check_range(&range)?;
        check_text(text)?;
        self.check_size(range.len(), text.len())?;
        let start_in_units = match start_in_units {
            Some(units) => units,
            None => bytes_to_units_from(&self.text, self.known, range.start)
                .map_err(OperationError::Position)?,
        };
        let removed = self.text[range.clone()].to_string();
        let in_bytes = Applied {
            start: range.start,
            removed: range.len(),
            inserted: text.len(),
        };
        let in_units = Applied {
            start: start_in_units,
            removed: units_in(&removed),
            inserted: units_in(text),
        };
        self.text.replace_range(range.clone(), text);
        self.revision += 1;
        self.remember(in_bytes, in_units);
        // The end of what was put in is where typing goes on. The text before it is settled,
        // so the place is known in both units.
        self.known = Known {
            bytes: range.start + text.len(),
            units: start_in_units + in_units.inserted,
        };
        Ok(Change {
            applied: in_bytes,
            inverse: Replacement {
                range: range.start..range.start + text.len(),
                text: removed,
            },
            revision: self.revision,
        })
    }

    /// Applies an operation. A document changes through two paths and through nothing else:
    /// this function and the next both end in the replacement of one range, above; the
    /// replacements of a difference are written by a path of their own, further below.
    ///
    /// The document keeps no author. It applies the replacement and remembers where; who
    /// made a change is carried by the operation for whoever records history.
    pub fn apply(&mut self, operation: &Operation) -> Result<Change, OperationError> {
        let range = &operation.replacement.range;
        let range = self.moved_to_now(
            in_64_bits(range.start),
            in_64_bits(range.end),
            operation.revision,
            false,
        )?;
        self.replace(range, &operation.replacement.text, None)
    }

    /// Applies an operation that came across the `Bridge`: it is moved in units, and only then
    /// converted to bytes, in the text as it is now.
    pub fn apply_in_units(
        &mut self,
        operation: &OperationInUnits,
    ) -> Result<Change, OperationError> {
        if !matches!(operation.author.as_str(), "you" | "outside") {
            return Err(OperationError::AuthorUnknown);
        }
        let units = self.moved_to_now(operation.start, operation.end, operation.revision, true)?;
        let range = {
            // Converted from the place the document knows, and the end from the start: the
            // text between is read, not the whole document.
            let start = units_to_bytes_from(&self.text, self.known, units.start);
            let end_from = match start {
                Ok(bytes) => Known {
                    bytes,
                    units: units.start,
                },
                Err(_) => self.known,
            };
            let ends = [start, units_to_bytes_from(&self.text, end_from, units.end)];
            // Out of range is said before inside a character, whichever end it is.
            if ends.contains(&Err(PositionError::OutOfRange)) {
                return Err(OperationError::Position(PositionError::OutOfRange));
            }
            match ends {
                [Ok(start), Ok(end)] => start..end,
                _ => return Err(OperationError::Position(PositionError::InsideACharacter)),
            }
        };
        self.replace(range, &operation.text, Some(units.start))
    }

    /// Applies the replacements of a difference: in ascending order, not overlapping, all
    /// against the text as it is. The result is that of applying them from the last to the
    /// first, each as an operation of its own, so each makes a revision. Gives back the
    /// replacements that undo them, in ascending order, against the text as it is afterwards.
    ///
    /// This is the second path a document changes through. The new text is written in one
    /// pass, so that a write from outside that changed every line costs no more than one that
    /// changed a few. While it is written, the old text is still held. It takes no author:
    /// the document keeps none.
    pub fn apply_difference(
        &mut self,
        replacements: &[Replacement],
    ) -> Result<Vec<Replacement>, OperationError> {
        let (mut after, mut removed, mut inserted) = (0, 0, 0);
        for replacement in replacements {
            if replacement.range.start < after {
                return Err(OperationError::Position(PositionError::OutOfRange));
            }
            self.check_range(&replacement.range)?;
            after = replacement.range.end;
            removed += replacement.range.len();
            inserted += replacement.text.len();
        }
        for replacement in replacements {
            check_text(&replacement.text)?;
        }
        self.check_size(removed, inserted)?;

        let mut text = String::with_capacity(self.text.len() - removed + inserted);
        let mut inverses = Vec::with_capacity(replacements.len());
        let mut applied = Vec::with_capacity(replacements.len());
        let (mut at, mut at_in_units) = (0, 0);
        for replacement in replacements {
            let range = replacement.range.clone();
            at_in_units += units_in(&self.text[at..range.start]);
            text.push_str(&self.text[at..range.start]);
            let old = &self.text[range.clone()];
            inverses.push(Replacement {
                range: text.len()..text.len() + replacement.text.len(),
                text: old.to_string(),
            });
            // Applied from the last to the first, each one finds the text before it untouched:
            // its place is its place in the old text.
            applied.push((
                Applied {
                    start: range.start,
                    removed: range.len(),
                    inserted: replacement.text.len(),
                },
                Applied {
                    start: at_in_units,
                    removed: units_in(old),
                    inserted: units_in(&replacement.text),
                },
            ));
            text.push_str(&replacement.text);
            at_in_units += units_in(old);
            at = range.end;
        }
        text.push_str(&self.text[at..]);
        self.text = text;
        self.revision += replacements.len() as u64;
        // The text before the first replacement is as it was, so its start is a known place.
        if let Some((in_bytes, in_units)) = applied.first() {
            self.known = Known {
                bytes: in_bytes.start,
                units: in_units.start,
            };
        }
        // The last one applied is the first replacement, so they are remembered in that order.
        let remembered = applied.len().min(OPERATIONS_REMEMBERED);
        for (in_bytes, in_units) in applied[..remembered].iter().rev() {
            self.remember(*in_bytes, *in_units);
        }
        Ok(inverses)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::positions::Positions;
    use crate::document::{OPERATIONS_REMEMBERED, SIZE_LIMIT};

    fn document(text: &str) -> Document {
        Document::from_bytes(text.as_bytes().to_vec()).expect("a document")
    }

    fn replace(range: Range<usize>, text: &str) -> Replacement {
        Replacement {
            range,
            text: text.to_string(),
        }
    }

    /// A range that ends before it starts.
    fn backwards(start: usize, end: usize) -> Range<usize> {
        Range { start, end }
    }

    fn operation(range: Range<usize>, text: &str, revision: u64) -> Operation {
        Operation {
            replacement: replace(range, text),
            author: Author::You,
            revision,
        }
    }

    fn in_units(start: u64, end: u64, text: &str, revision: u64) -> OperationInUnits {
        OperationInUnits {
            start,
            end,
            text: text.to_string(),
            author: "you".to_string(),
            revision,
        }
    }

    /// The same under a name that a closure called `in_units` does not hide.
    fn in_units_of(start: u64, end: u64, text: &str, revision: u64) -> OperationInUnits {
        in_units(start, end, text, revision)
    }

    fn applied(start: usize, removed: usize, inserted: usize) -> Applied {
        Applied {
            start,
            removed,
            inserted,
        }
    }

    /// Protects T2: an operation changes the bytes of its range and no other, and makes one
    /// revision.
    #[test]
    fn an_operation_changes_its_range_and_no_other_byte() {
        let mut document = document("\u{feff}one\r\ntwo\r\nthree");
        let change = document
            .apply(&operation(8..11, "2", 0))
            .expect("an operation that applies");
        assert_eq!(document.text(), "\u{feff}one\r\n2\r\nthree");
        assert_eq!(document.revision(), 1);
        assert_eq!(change.revision, 1);
        assert_eq!(change.applied, applied(8, 3, 1));
    }

    /// Protects T2 and undo: applying gives back the inverse, and the inverse, applied against
    /// the revision that applying produced, gives the original bytes back.
    #[test]
    fn the_inverse_gives_the_original_bytes_back() {
        let original = "# T\r\n\r\npara 🦌\n";
        for (range, text) in [
            (0..3, "## Title"),
            (7..7, "new "),
            (7..16, ""),
            (5..5, ""),
            (0..17, ""),
        ] {
            let mut document = document(original);
            let change = document
                .apply(&operation(range.clone(), text, 0))
                .expect("an operation that applies");
            assert_eq!(change.inverse.text, original[range.clone()]);
            assert_eq!(change.inverse.range, range.start..range.start + text.len());
            let undo = Operation {
                replacement: change.inverse,
                author: Author::You,
                revision: change.revision,
            };
            document.apply(&undo).expect("the inverse applies");
            assert_eq!(document.text(), original);
            assert_eq!(document.revision(), 2);
        }
    }

    /// Protects the owner's decision of 2026-12-29: an operation may run from the middle of
    /// one block, over a gap, into the middle of another.
    #[test]
    fn an_operation_may_cover_several_blocks() {
        let mut document = document("# Title\n\nfirst paragraph\n\nsecond paragraph\n");
        document
            .apply(&operation(15..33, "", 0))
            .expect("an operation across blocks");
        assert_eq!(document.text(), "# Title\n\nfirst paragraph\n");
    }

    /// Protects the form of an operation: an empty range inserts, an empty text deletes, and
    /// an operation with both empty changes nothing and still makes a revision.
    #[test]
    fn inserting_deleting_and_changing_nothing_each_make_a_revision() {
        let mut document = document("ac");
        document
            .apply(&operation(1..1, "b", 0))
            .expect("an insertion");
        assert_eq!(document.text(), "abc");
        document.apply(&operation(0..1, "", 1)).expect("a deletion");
        assert_eq!(document.text(), "bc");
        document.apply(&operation(2..2, "", 2)).expect("nothing");
        assert_eq!(document.text(), "bc");
        assert_eq!(document.revision(), 3);
    }

    /// Protects the codes of a refused operation, and that the document is unchanged by one.
    #[test]
    fn a_refused_operation_leaves_the_document_alone() {
        let text = "a🦌b";
        let refusals = [
            (operation(0..1, "x", 1), "revision_unknown"),
            (operation(backwards(3, 2), "x", 0), "position_out_of_range"),
            (operation(0..7, "x", 0), "position_out_of_range"),
            (operation(7..7, "x", 0), "position_out_of_range"),
            (operation(2..5, "x", 0), "position_inside_a_character"),
            (operation(1..3, "x", 0), "position_inside_a_character"),
            (operation(0..1, "x\0", 0), "operation_text_is_not_text"),
        ];
        for (refused, code) in refusals {
            let mut document = document(text);
            let error = document.apply(&refused).expect_err("a refusal");
            assert_eq!(error.code(), code, "{refused:?}");
            assert_eq!(document.text(), text);
            assert_eq!(document.revision(), 0);
        }
    }

    /// Protects the order of refusals, which the edit cases show: the revision is judged before
    /// the range, and a range that is backwards before one that is out of range.
    #[test]
    fn the_first_refusal_that_holds_is_the_one_given() {
        let mut document = document("abc");
        let code = |document: &mut Document, operation: Operation| {
            document.apply(&operation).expect_err("a refusal").code()
        };
        assert_eq!(
            code(&mut document, operation(999..999, "\0", 7)),
            "revision_unknown"
        );
        assert_eq!(
            code(&mut document, operation(backwards(999, 1), "\0", 0)),
            "position_out_of_range"
        );
        assert_eq!(
            code(&mut document, operation(1..999, "\0", 0)),
            "position_out_of_range"
        );
        assert_eq!(
            code(&mut document, operation(1..2, "\0", 0)),
            "operation_text_is_not_text"
        );
    }

    /// Protects T2 and T9 (finding 1 of the review of 0.1.2): a late operation with a position
    /// no text can hold is refused with `position_out_of_range`. It is not moved to somewhere
    /// else, the core does not stop, and the text and the revision are as before.
    #[test]
    fn a_late_operation_with_a_position_no_text_can_hold_is_refused() {
        for position in [usize::MAX, usize::MAX - 4, SIZE_LIMIT + 1] {
            let mut document = document("abcdefgh");
            document
                .apply(&operation(0..0, "12345", 0))
                .expect("an insertion");
            let error = document
                .apply(&operation(position..position, "X", 0))
                .expect_err("a refusal in bytes");
            assert_eq!(error.code(), "position_out_of_range", "{position}");
            for in_64_bits in [position as u64, u64::MAX, u64::from(u32::MAX)] {
                let error = document
                    .apply_in_units(&in_units(in_64_bits, in_64_bits, "X", 0))
                    .expect_err("a refusal in units");
                assert_eq!(error.code(), "position_out_of_range", "{in_64_bits}");
            }
            assert_eq!(document.text(), "12345abcdefgh");
            assert_eq!(document.revision(), 1);
        }
    }

    /// Protects the order of refusals (finding 1 of the review of 0.1.2): a range that ends
    /// past what any text can hold is refused before it is moved, so both builds of the core
    /// give the same code whatever was applied in between. The largest position a text can
    /// have is still moved, and judged by what it meets.
    #[test]
    fn a_position_no_text_can_hold_is_refused_before_it_is_moved() {
        let mut document = document("abcdefghijklmnop");
        document
            .apply(&operation(0..0, "12345", 0))
            .expect("an insertion");
        document
            .apply(&operation(10..11, "F", 1))
            .expect("a replacement");
        let code = |document: &mut Document, range: Range<usize>| {
            document
                .apply(&operation(range, "x", 0))
                .expect_err("a refusal")
                .code()
        };
        assert_eq!(
            code(&mut document, 0..SIZE_LIMIT + 1),
            "position_out_of_range"
        );
        assert_eq!(
            code(&mut document, 0..SIZE_LIMIT),
            "operation_overlaps_a_later_change"
        );
        assert_eq!(
            code(&mut document, SIZE_LIMIT..SIZE_LIMIT),
            "position_out_of_range"
        );
        assert_eq!(document.text(), "12345abcdeFghijklmnop");
        assert_eq!(document.revision(), 2);
    }

    /// Protects T2 (finding 1 of the review of 0.1.2): moving a range never wraps and never
    /// stops the core. Where a sum is a number the core cannot hold, the answer is
    /// `position_out_of_range`; the largest number that still fits is moved.
    #[test]
    fn moving_a_range_never_wraps() {
        let out = Err(OperationError::Position(PositionError::OutOfRange));
        let largest = usize::MAX;
        // Row 4: shifted past the largest number.
        assert_eq!(moved_over(largest..largest, &applied(0, 0, 5)), out);
        assert_eq!(moved_over(largest - 5..largest - 4, &applied(0, 0, 5)), out);
        assert_eq!(moved_over(largest - 4..largest, &applied(0, 4, 5)), out);
        // Row 2: an insertion at the place of an insertion.
        assert_eq!(moved_over(largest..largest, &applied(largest, 0, 1)), out);
        // What still fits is moved.
        assert_eq!(
            moved_over(largest - 5..largest - 5, &applied(0, 0, 5)),
            Ok(largest..largest)
        );
        assert_eq!(
            moved_over(largest..largest, &applied(0, 5, 0)),
            Ok(largest - 5..largest - 5)
        );
        // An applied operation that itself reaches past the largest number moves nothing
        // that lies before it.
        assert_eq!(moved_over(7..9, &applied(largest, 1, 0)), Ok(7..9));
        assert_eq!(moved_over(7..9, &applied(largest, 0, largest)), Ok(7..9));
        assert_eq!(
            moved_over(largest..largest, &applied(largest - 1, 2, 0)),
            Err(OperationError::OverlapsALaterChange)
        );
        // A range that ends before it starts is no range: it is not moved below zero.
        assert_eq!(moved_over(backwards(9, 3), &applied(2, 5, 0)), out);
    }

    /// Protects T9 and the code `document_too_large`: an operation that would make the
    /// document larger than 50 MB is refused with the numbers.
    #[test]
    #[ignore = "slow"]
    fn an_operation_that_would_pass_the_size_limit_is_refused() {
        let mut document =
            Document::from_bytes(vec![b'a'; SIZE_LIMIT - 1]).expect("a document within the limit");
        document
            .apply(&operation(0..0, "b", 0))
            .expect("up to the limit");
        let error = document
            .apply(&operation(0..1, "cc", 1))
            .expect_err("too large");
        assert_eq!(
            error,
            OperationError::TooLarge {
                size: SIZE_LIMIT + 1,
                limit: SIZE_LIMIT
            }
        );
        assert_eq!(error.code(), "document_too_large");
        assert_eq!(document.revision(), 1);
    }

    /// Protects the table of "Revisions": each row, on a concrete range.
    #[test]
    fn a_range_is_moved_over_an_applied_operation_by_the_table() {
        let overlaps = Err(OperationError::OverlapsALaterChange);
        // Row 1: the applied operation changed nothing.
        assert_eq!(moved_over(3..8, &applied(5, 0, 0)), Ok(3..8));
        // Row 2: two insertions at the same place. What came first stays first.
        assert_eq!(moved_over(5..5, &applied(5, 0, 4)), Ok(9..9));
        // Row 3: it ends at or before the start.
        assert_eq!(moved_over(1..5, &applied(5, 2, 9)), Ok(1..5));
        assert_eq!(moved_over(5..5, &applied(5, 2, 9)), Ok(5..5));
        assert_eq!(moved_over(3..8, &applied(8, 0, 4)), Ok(3..8));
        // Row 4: it starts at or after the end.
        assert_eq!(moved_over(7..9, &applied(5, 2, 9)), Ok(14..16));
        assert_eq!(moved_over(7..7, &applied(5, 2, 0)), Ok(5..5));
        assert_eq!(moved_over(3..8, &applied(3, 0, 4)), Ok(7..12));
        // Row 5: the ranges share a byte, or one inserts strictly inside the other.
        assert_eq!(moved_over(3..8, &applied(7, 4, 1)), overlaps);
        assert_eq!(moved_over(3..8, &applied(1, 3, 0)), overlaps);
        assert_eq!(moved_over(3..8, &applied(5, 0, 4)), overlaps);
        assert_eq!(moved_over(6..6, &applied(5, 2, 9)), overlaps);
        assert_eq!(moved_over(3..8, &applied(3, 5, 5)), overlaps);
        assert_eq!(
            OperationError::OverlapsALaterChange.code(),
            "operation_overlaps_a_later_change"
        );
    }

    /// Protects revisions: an operation made against an older revision is moved over what was
    /// applied in between, and refused when it overlaps it.
    #[test]
    fn a_late_operation_is_moved_over_what_came_in_between() {
        let mut document = document("one two three");
        document.apply(&operation(0..3, "1", 0)).expect("the first");
        // Made against revision 0, where "three" was at 8..13. It is now at 6..11.
        let change = document
            .apply(&operation(8..13, "3", 0))
            .expect("a late operation after the change");
        assert_eq!(document.text(), "1 two 3");
        assert_eq!(change.applied, applied(6, 5, 1));
        // Made against revision 0, where "two" was at 4..7; one change before it, one after.
        document
            .apply(&operation(4..7, "2", 0))
            .expect("a late operation between");
        assert_eq!(document.text(), "1 2 3");
        // Made against revision 0, and it shares a byte with the first change.
        let error = document
            .apply(&operation(2..5, "x", 0))
            .expect_err("an overlap");
        assert_eq!(error, OperationError::OverlapsALaterChange);
        assert_eq!(document.text(), "1 2 3");
        assert_eq!(document.revision(), 3);
    }

    /// Protects the limit of 1,024 remembered operations and the code `revision_too_old`.
    #[test]
    fn an_operation_older_than_what_is_remembered_is_refused() {
        assert_eq!(OPERATIONS_REMEMBERED, 1024);
        let mut document = document("start");
        for revision in 0..1025 {
            let end = document.text().len();
            document
                .apply(&operation(end..end, "x", revision))
                .expect("typing at the end");
        }
        let error = document
            .apply(&operation(0..0, "y", 0))
            .expect_err("too old");
        assert_eq!(error.code(), "revision_too_old");
        document
            .apply(&operation(0..0, "y", 1))
            .expect("just remembered");
        assert!(document.text().starts_with("ystartxxx"));
    }

    /// Protects undo after many edits: whoever keeps an inverse moves it over each later
    /// operation with the same function, and it still gives the original bytes back.
    #[test]
    fn an_inverse_kept_current_undoes_after_any_number_of_edits() {
        let mut document = document("keep this. ");
        let first = document
            .apply(&operation(5..9, "that", 0))
            .expect("the edit");
        let mut inverse = first.inverse;
        for revision in 1..3001 {
            let at = if revision % 2 == 0 {
                0
            } else {
                document.text().len()
            };
            let change = document
                .apply(&operation(at..at, "é", revision))
                .expect("typing");
            inverse.range = moved_over(inverse.range, &change.applied).expect("no overlap");
        }
        let undo = Operation {
            replacement: inverse,
            author: Author::You,
            revision: document.revision(),
        };
        document.apply(&undo).expect("the inverse");
        assert!(document.text().contains("keep this. "));
        assert!(!document.text().contains("that"));
    }

    /// Protects the unit across the `Bridge`: positions are UTF-16 code units, and an emoji
    /// before the range catches a mistake.
    #[test]
    fn an_operation_across_the_bridge_counts_in_units() {
        let mut document = document("🦌 one\r\ntwo");
        let change = document
            .apply_in_units(&in_units(3, 6, "1", 0))
            .expect("an operation in units");
        assert_eq!(document.text(), "🦌 1\r\ntwo");
        assert_eq!(change.applied, applied(5, 3, 1));
        let error = document
            .apply_in_units(&in_units(1, 2, "x", 1))
            .expect_err("inside");
        assert_eq!(error.code(), "position_inside_a_character");
        let error = document
            .apply_in_units(&in_units(0, 99, "x", 1))
            .expect_err("past the end");
        assert_eq!(error.code(), "position_out_of_range");
        let error = document
            .apply_in_units(&in_units(2, 1, "x", 1))
            .expect_err("backwards");
        assert_eq!(error.code(), "position_out_of_range");
    }

    /// Protects T2 and speed (finding 6 of the review of 0.1.2): the document converts the
    /// positions of an operation from the place where the last one ended, forwards or
    /// backwards, and not from a table of the whole text. Operations far apart in a text of
    /// 30 KB, across the `Bridge` in units and inside the core in bytes, land where a table of
    /// the whole text puts them.
    #[test]
    fn operations_far_apart_are_converted_from_where_the_last_one_ended() {
        let original: String = (0..2000).map(|line| format!("é🦌 w{line} \r\n")).collect();
        let mut document = document(&original);
        let mut expected = original.clone();
        // Far on, a line back, far back, a line on, the last line, the first, the middle.
        for (step, line) in [1500, 1499, 3, 4, 1999, 0, 1000, 1001]
            .into_iter()
            .enumerate()
        {
            let word = format!("w{line} ");
            let start = expected.find(&word).expect("the word of the line");
            let range = start..start + word.len() - 1;
            let revision = document.revision();
            if step % 3 == 2 {
                document
                    .apply(&operation(range.clone(), "é", revision))
                    .expect("an operation in bytes");
                expected.replace_range(range, "é");
            } else {
                let table = Positions::of(&expected);
                let in_units = |bytes: usize| table.bytes_to_units(bytes).expect("units") as u64;
                document
                    .apply_in_units(&in_units_of(
                        in_units(range.start),
                        in_units(range.end),
                        "🦌",
                        revision,
                    ))
                    .expect("an operation in units");
                expected.replace_range(range, "🦌");
            }
            assert!(document.text() == expected, "after line {line}");
        }
        // Between the two units of a deer far back, and past the end: refused as ever.
        let revision = document.revision();
        let error = document
            .apply_in_units(&in_units_of(2, 2, "x", revision))
            .expect_err("inside a character");
        assert_eq!(error.code(), "position_inside_a_character");
        let past = units_in(&expected) as u64 + 1;
        let error = document
            .apply_in_units(&in_units_of(0, past, "x", revision))
            .expect_err("past the end");
        assert_eq!(error.code(), "position_out_of_range");
        assert!(document.text() == expected);
    }

    /// Protects the authors: `you` and `outside` are known; anything else is refused with
    /// `author_unknown`, before anything else is judged.
    #[test]
    fn an_author_that_is_not_known_is_refused() {
        let mut document = document("abc");
        let mut by = |author: &str, revision: u64| {
            let mut operation = in_units(0, 1, "x", revision);
            operation.author = author.to_string();
            document.apply_in_units(&operation).map(|_| ())
        };
        assert_eq!(by("you", 0), Ok(()));
        assert_eq!(by("outside", 1), Ok(()));
        assert_eq!(by("an agent", 99), Err(OperationError::AuthorUnknown));
        assert_eq!(by("", 2), Err(OperationError::AuthorUnknown));
        assert_eq!(OperationError::AuthorUnknown.code(), "author_unknown");
    }

    /// Protects moving in units: a late operation across the `Bridge` is moved in units and
    /// then converted, also when what came in between changed the bytes and the units before
    /// it by different amounts.
    #[test]
    fn a_late_operation_across_the_bridge_is_moved_in_units() {
        let mut document = document("one two three");
        // Four bytes and two units go in before "three".
        document
            .apply_in_units(&in_units(0, 0, "🦌", 0))
            .expect("the first");
        document
            .apply_in_units(&in_units(8, 13, "3", 0))
            .expect("a late operation");
        assert_eq!(document.text(), "🦌one two 3");
        // The same after an operation that came in bytes.
        document.apply(&operation(0..4, "é", 2)).expect("in bytes");
        document
            .apply_in_units(&in_units(6, 9, "2", 2))
            .expect("a late operation after one in bytes");
        assert_eq!(document.text(), "éone 2 3");
        let error = document
            .apply_in_units(&in_units(0, 3, "x", 2))
            .expect_err("it overlaps the change in bytes");
        assert_eq!(error, OperationError::OverlapsALaterChange);
    }

    /// Protects T2 (finding 4 of the review of 0.1.2): what a document remembers of an applied
    /// operation is where it started in units, not in bytes, also for an operation that came
    /// in bytes and for each replacement of a difference. A deer before the place that changes
    /// is four bytes and two units, so the two differ. A keystroke from the page that was made
    /// one revision earlier, right after the replaced range, lands right after it.
    #[test]
    fn a_late_keystroke_lands_after_a_change_that_came_in_bytes() {
        let text = "🦌 one two three";
        let (one, three) = (replace(5..8, "1"), replace(13..18, "3"));
        // Right after "one", in units: the deer is two, the space one, the word three.
        let keystroke = |revision: u64| in_units(6, 6, "!", revision);

        // One operation in bytes, and the keystroke made before it.
        let mut after_one = document(text);
        after_one
            .apply(&operation(5..8, "1", 0))
            .expect("an operation in bytes");
        after_one
            .apply_in_units(&keystroke(0))
            .expect("the late keystroke");
        assert_eq!(after_one.text(), "🦌 1! two three");

        // A difference of two replacements, applied together. They count as applied from the
        // last to the first, so the keystroke made one revision earlier saw "three" replaced
        // and "one" not yet.
        let mut together = document(text);
        together
            .apply_difference(&[one.clone(), three.clone()])
            .expect("a difference");
        assert_eq!(together.text(), "🦌 1 two 3");
        together
            .apply_in_units(&keystroke(1))
            .expect("the late keystroke");

        // The same replacements one by one give the same text, before and after the keystroke.
        let mut one_by_one = document(text);
        for (revision, replacement) in [(0, three), (1, one)] {
            one_by_one
                .apply(&Operation {
                    replacement,
                    author: Author::Outside,
                    revision,
                })
                .expect("from the last to the first");
        }
        one_by_one
            .apply_in_units(&keystroke(1))
            .expect("the late keystroke");
        assert_eq!(together.text(), "🦌 1! two 3");
        assert_eq!(one_by_one.text(), together.text());
        assert_eq!(one_by_one.revision(), together.revision());
    }

    /// Protects T9 and the code `document_too_large` (finding 4 of the review of 0.1.2): a
    /// difference is held to the limit of size like any operation. One that would make the
    /// document larger than 50 MB is refused with the numbers, and the text and the revision
    /// are unchanged.
    #[test]
    #[ignore = "slow"]
    fn a_difference_that_would_pass_the_size_limit_is_refused() {
        let mut document =
            Document::from_bytes(vec![b'a'; SIZE_LIMIT - 1]).expect("a document within the limit");
        let too_large = Err(OperationError::TooLarge {
            size: SIZE_LIMIT + 1,
            limit: SIZE_LIMIT,
        });
        assert_eq!(document.apply_difference(&[replace(0..0, "bb")]), too_large);
        assert_eq!(
            document.apply_difference(&[replace(0..1, ""), replace(5..5, "bbb")]),
            too_large
        );
        assert_eq!(document.revision(), 0);
        assert_eq!(document.text().len(), SIZE_LIMIT - 1);
        assert!(document.text().bytes().all(|byte| byte == b'a'));
        // Up to the limit it applies.
        document
            .apply_difference(&[replace(0..1, ""), replace(5..5, "bb")])
            .expect("exactly the limit");
        assert_eq!(document.text().len(), SIZE_LIMIT);
        assert_eq!(document.revision(), 2);
    }

    /// Protects the difference as operations: the replacements of a difference are applied as
    /// if from the last to the first, however many there are, and the replacements given back
    /// undo them.
    #[test]
    fn the_replacements_of_a_difference_are_applied_together() {
        let original = "a\nb\nc\n".repeat(1000);
        // Every line ending becomes a Windows one: 3,000 replacements, more than are remembered.
        let replacements: Vec<Replacement> = original
            .match_indices('\n')
            .map(|(at, _)| replace(at..at + 1, "\r\n"))
            .collect();
        assert_eq!(replacements.len(), 3000);

        let mut together = document(&original);
        let inverses = together
            .apply_difference(&replacements)
            .expect("a difference");
        assert_eq!(together.text(), "a\r\nb\r\nc\r\n".repeat(1000));
        assert_eq!(together.revision(), 3000);

        let mut one_by_one = document(&original);
        for replacement in replacements.iter().rev() {
            let revision = one_by_one.revision();
            one_by_one
                .apply(&Operation {
                    replacement: replacement.clone(),
                    author: Author::Outside,
                    revision,
                })
                .expect("from the last to the first");
        }
        assert_eq!(together.text(), one_by_one.text());
        assert_eq!(together.revision(), one_by_one.revision());

        // A late operation is moved over the last of them alike in both.
        for document in [&mut together, &mut one_by_one] {
            document
                .apply(&operation(5..6, "B", 2999))
                .expect("moved over the last one applied, which was the first line's ending");
            assert!(document.text().starts_with("a\r\nb\r\nB\r\n"));
        }

        let mut undone = document(&original);
        undone
            .apply_difference(&replacements)
            .expect("a difference");
        undone.apply_difference(&inverses).expect("the inverses");
        assert_eq!(undone.text(), original);
    }

    /// Protects T2 for a difference: replacements that are out of order, overlap, or split a
    /// character are refused, and the document is unchanged.
    #[test]
    fn a_difference_that_is_not_well_formed_is_refused() {
        let cases = [
            (
                vec![replace(2..3, "x"), replace(0..1, "y")],
                "position_out_of_range",
            ),
            (
                vec![replace(0..2, "x"), replace(1..3, "y")],
                "position_out_of_range",
            ),
            (vec![replace(0..9, "x")], "position_out_of_range"),
            (
                vec![replace(0..1, "x"), replace(4..5, "y")],
                "position_inside_a_character",
            ),
            (vec![replace(0..1, "\0")], "operation_text_is_not_text"),
        ];
        for (replacements, code) in cases {
            let mut document = document("abc🦌");
            let error = document
                .apply_difference(&replacements)
                .expect_err("a refusal");
            assert_eq!(error.code(), code, "{replacements:?}");
            assert_eq!(document.text(), "abc🦌");
            assert_eq!(document.revision(), 0);
        }
    }
}
