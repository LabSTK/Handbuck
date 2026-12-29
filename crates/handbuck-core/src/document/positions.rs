//! Positions: bytes inside the core, UTF-16 code units across the `Bridge`, and line with
//! column. See "Positions" in `docs/spec/document-model.md`.

/// Why a position could not be converted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionError {
    OutOfRange,
    InsideACharacter,
}

impl PositionError {
    pub fn code(self) -> &'static str {
        match self {
            Self::OutOfRange => "position_out_of_range",
            Self::InsideACharacter => "position_inside_a_character",
        }
    }
}

/// A line, counted from 0, and a column in UTF-16 code units from the start of that line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineColumn {
    pub line: usize,
    pub column: usize,
}

/// How many UTF-16 code units a text is.
pub fn units_in(text: &str) -> usize {
    // Every character is one unit, and one that takes four bytes is two. A byte that continues
    // a character starts with the bits 10.
    text.bytes()
        .map(|byte| usize::from(byte & 0xc0 != 0x80) + usize::from(byte >= 0xf0))
        .sum()
}

/// Where the line that starts at `start` ends: the offset just after its line ending, or the
/// end of the text. `None` when no line ending follows.
pub(crate) fn after_line_ending(bytes: &[u8], start: usize) -> Option<usize> {
    let at = start
        + bytes[start..]
            .iter()
            .position(|byte| matches!(byte, b'\n' | b'\r'))?;
    if bytes[at] == b'\r' && bytes.get(at + 1) == Some(&b'\n') {
        Some(at + 2)
    } else {
        Some(at + 1)
    }
}

/// How far apart the marks are, in bytes. A conversion reads at most this much text.
const MARK_EVERY: usize = 1024;

/// Converts positions of one text. Made once for a text and asked many times: making it reads
/// the whole text, asking it reads at most a thousand bytes.
pub struct Positions<'a> {
    text: &'a str,
    /// The byte offset at which each line starts. The first is 0.
    line_starts: Vec<usize>,
    /// Places in the text, about [`MARK_EVERY`] bytes apart, as (bytes, units). The first is
    /// the start of the text.
    marks: Vec<(usize, usize)>,
}

impl<'a> Positions<'a> {
    pub fn of(text: &'a str) -> Self {
        let bytes = text.as_bytes();
        let mut line_starts = vec![0];
        while let Some(next) = after_line_ending(bytes, line_starts[line_starts.len() - 1]) {
            line_starts.push(next);
        }
        let mut marks = vec![(0, 0)];
        let (mut at, mut units) = (0, 0);
        while bytes.len() - at > MARK_EVERY {
            let mut next = at + MARK_EVERY;
            while !text.is_char_boundary(next) {
                next += 1;
            }
            units += units_in(&text[at..next]);
            at = next;
            marks.push((at, units));
        }
        Self {
            text,
            line_starts,
            marks,
        }
    }

    /// How many lines the text has. A text that ends with a line ending has an empty last line.
    pub fn lines(&self) -> usize {
        self.line_starts.len()
    }

    pub fn bytes_to_units(&self, bytes: usize) -> Result<usize, PositionError> {
        if bytes > self.text.len() {
            return Err(PositionError::OutOfRange);
        }
        if !self.text.is_char_boundary(bytes) {
            return Err(PositionError::InsideACharacter);
        }
        let mark = self.marks.partition_point(|(at, _)| *at <= bytes) - 1;
        let (at, units) = self.marks[mark];
        Ok(units + units_in(&self.text[at..bytes]))
    }

    pub fn units_to_bytes(&self, units: usize) -> Result<usize, PositionError> {
        let mark = self.marks.partition_point(|(_, at)| *at <= units) - 1;
        let (mut bytes, mut counted) = self.marks[mark];
        for character in self.text[bytes..].chars() {
            if counted >= units {
                break;
            }
            counted += character.len_utf16();
            bytes += character.len_utf8();
        }
        match counted.cmp(&units) {
            std::cmp::Ordering::Equal => Ok(bytes),
            std::cmp::Ordering::Greater => Err(PositionError::InsideACharacter),
            std::cmp::Ordering::Less => Err(PositionError::OutOfRange),
        }
    }

    pub fn units_to_line_column(&self, units: usize) -> Result<LineColumn, PositionError> {
        let bytes = self.units_to_bytes(units)?;
        let line = self.line_starts.partition_point(|start| *start <= bytes) - 1;
        let line_start = self.bytes_to_units(self.line_starts[line])?;
        Ok(LineColumn {
            line,
            column: units - line_start,
        })
    }

    pub fn line_column_to_units(&self, at: LineColumn) -> Result<usize, PositionError> {
        let start = *self
            .line_starts
            .get(at.line)
            .ok_or(PositionError::OutOfRange)?;
        // The columns of a line stop before its ending is over; the last line has no ending.
        let columns = match self.line_starts.get(at.line + 1) {
            Some(next) => units_in(&self.text[start..*next]),
            None => units_in(&self.text[start..]) + 1,
        };
        if at.column >= columns {
            return Err(PositionError::OutOfRange);
        }
        let units = self.bytes_to_units(start)? + at.column;
        self.units_to_bytes(units)?;
        Ok(units)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: Result<usize, PositionError> = Err(PositionError::OutOfRange);
    const INSIDE: Result<usize, PositionError> = Err(PositionError::InsideACharacter);

    fn at(line: usize, column: usize) -> LineColumn {
        LineColumn { line, column }
    }

    /// Protects the unit of positions: an emoji is four bytes and two units, a letter with a
    /// combining accent is two characters, and a byte-order mark is three bytes and one unit.
    #[test]
    fn bytes_and_units_agree_around_emoji_and_combined_characters() {
        let text = "\u{feff}a🦌e\u{301}z";
        let positions = Positions::of(text);
        assert_eq!(units_in(text), 7);
        // (bytes, units) at the start of each character and at the end.
        for (bytes, units) in [(0, 0), (3, 1), (4, 2), (8, 4), (9, 5), (11, 6), (12, 7)] {
            assert_eq!(positions.bytes_to_units(bytes), Ok(units), "bytes {bytes}");
            assert_eq!(positions.units_to_bytes(units), Ok(bytes), "units {units}");
        }
    }

    /// Protects the code `position_inside_a_character`: a byte offset inside a character and a
    /// unit offset between the two units of an emoji are refused, never rounded.
    #[test]
    fn a_position_inside_a_character_is_refused() {
        let positions = Positions::of("a🦌");
        for bytes in [2, 3, 4] {
            assert_eq!(positions.bytes_to_units(bytes), INSIDE, "bytes {bytes}");
        }
        assert_eq!(positions.units_to_bytes(2), INSIDE);
        assert_eq!(
            positions.units_to_line_column(2),
            Err(PositionError::InsideACharacter)
        );
        assert_eq!(positions.line_column_to_units(at(0, 2)), INSIDE);
        assert_eq!(
            PositionError::InsideACharacter.code(),
            "position_inside_a_character"
        );
    }

    /// Protects the code `position_out_of_range`: a position past the end of the text is
    /// refused; the end of the text itself is a position.
    #[test]
    fn a_position_past_the_end_is_refused() {
        let positions = Positions::of("a🦌");
        assert_eq!(positions.bytes_to_units(5), Ok(3));
        assert_eq!(positions.bytes_to_units(6), OUT);
        assert_eq!(positions.units_to_bytes(3), Ok(5));
        assert_eq!(positions.units_to_bytes(4), OUT);
        assert_eq!(Positions::of("").units_to_bytes(0), Ok(0));
        assert_eq!(Positions::of("").units_to_bytes(1), OUT);
        assert_eq!(PositionError::OutOfRange.code(), "position_out_of_range");
    }

    /// Protects line and column: a line ends with `\n`, `\r\n` or a `\r` alone, the ending
    /// belongs to its line, and every position in units is exactly one line and column.
    #[test]
    fn every_position_is_exactly_one_line_and_column() {
        // The lines are "ab\r\n", "🦌\r\n", "\n" and "z", which has no ending.
        let text = "ab\r\n🦌\r\n\nz";
        let positions = Positions::of(text);
        assert_eq!(positions.lines(), 4);
        let expected = [
            (0, at(0, 0)),
            (1, at(0, 1)),
            (2, at(0, 2)), // before `\r`
            (3, at(0, 3)), // between `\r` and `\n`
            (4, at(1, 0)),
            (6, at(1, 2)),
            (7, at(1, 3)),
            (8, at(2, 0)),
            (9, at(3, 0)),
            (10, at(3, 1)), // the end of the text
        ];
        for (units, line_column) in expected {
            assert_eq!(
                positions.units_to_line_column(units),
                Ok(line_column),
                "{units}"
            );
            assert_eq!(
                positions.line_column_to_units(line_column),
                Ok(units),
                "{units}"
            );
        }
    }

    /// Protects line and column: a `\r` that no `\n` follows ends a line by itself.
    #[test]
    fn a_carriage_return_alone_ends_a_line() {
        let positions = Positions::of("a\rb\r\rc");
        assert_eq!(positions.lines(), 4);
        assert_eq!(positions.units_to_line_column(2), Ok(at(1, 0)));
        assert_eq!(positions.units_to_line_column(4), Ok(at(2, 0)));
        assert_eq!(positions.units_to_line_column(5), Ok(at(3, 0)));
    }

    /// Protects line and column: a text that ends with a line ending has an empty last line,
    /// and a text with nothing in it has one empty line.
    #[test]
    fn the_last_line_may_be_empty() {
        let positions = Positions::of("a\n");
        assert_eq!(positions.lines(), 2);
        assert_eq!(positions.units_to_line_column(2), Ok(at(1, 0)));
        assert_eq!(positions.line_column_to_units(at(1, 0)), Ok(2));
        let empty = Positions::of("");
        assert_eq!(empty.lines(), 1);
        assert_eq!(empty.units_to_line_column(0), Ok(at(0, 0)));
        assert_eq!(empty.line_column_to_units(at(0, 0)), Ok(0));
    }

    /// Protects the code `position_out_of_range`: a line that does not exist and a column
    /// that is not one of its line are refused. The position after a line's ending is column 0
    /// of the next line and no column of the line before.
    #[test]
    fn a_line_or_a_column_that_does_not_exist_is_refused() {
        let positions = Positions::of("ab\r\ncd");
        assert_eq!(positions.line_column_to_units(at(0, 3)), Ok(3));
        assert_eq!(positions.line_column_to_units(at(0, 4)), OUT);
        assert_eq!(positions.line_column_to_units(at(1, 2)), Ok(6));
        assert_eq!(positions.line_column_to_units(at(1, 3)), OUT);
        assert_eq!(positions.line_column_to_units(at(2, 0)), OUT);
    }

    /// Protects the conversions on a large text: a position far into a long line, and far into
    /// many lines, converts both ways.
    #[test]
    fn positions_convert_far_into_a_text() {
        let long_line = "é🦌x".repeat(5000);
        let positions = Positions::of(&long_line);
        assert_eq!(units_in(&long_line), 20_000);
        assert_eq!(positions.bytes_to_units(7 * 4999), Ok(4 * 4999));
        assert_eq!(positions.units_to_bytes(4 * 4999 + 1), Ok(7 * 4999 + 2));
        assert_eq!(positions.units_to_bytes(4 * 4999 + 2), INSIDE);

        let many_lines = "é🦌\n".repeat(5000);
        let positions = Positions::of(&many_lines);
        assert_eq!(positions.lines(), 5001);
        assert_eq!(
            positions.units_to_line_column(4 * 4000 + 1),
            Ok(at(4000, 1))
        );
        assert_eq!(
            positions.line_column_to_units(at(4000, 1)),
            Ok(4 * 4000 + 1)
        );
        assert_eq!(positions.bytes_to_units(7 * 4000 + 2), Ok(4 * 4000 + 1));
    }
}
