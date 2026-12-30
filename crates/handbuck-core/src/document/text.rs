//! A document: its text, its revision, and what was found in the text. See "The text" in
//! `docs/spec/document-model.md`.

use std::collections::VecDeque;

use super::SIZE_LIMIT;
use super::operation::Applied;
use super::positions::{Known, after_line_ending};

/// The byte-order mark, which a text may start with.
pub(crate) const BYTE_ORDER_MARK: char = '\u{feff}';

/// Why bytes are not a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentError {
    /// More bytes than the limit. Both numbers are in bytes.
    TooLarge { size: usize, limit: usize },
    /// Not valid UTF-8, or a NUL in it.
    NotText,
}

impl DocumentError {
    pub fn code(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "document_too_large",
            Self::NotText => "not_a_text_document",
        }
    }
}

/// A kind of line ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
    Cr,
}

/// What was found in a text. None of it is ever normalised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// The line ending that ends the most lines.
    pub line_ending: LineEnding,
    /// Whether more than one kind of line ending ends a line.
    pub mixed_endings: bool,
    pub byte_order_mark: bool,
    pub last_line_ends: bool,
}

/// Reads what was found in a text.
pub fn found_in(text: &str) -> Found {
    let bytes = text.as_bytes();
    let (mut lf, mut crlf, mut cr) = (0usize, 0usize, 0usize);
    let mut at = 0;
    while let Some(next) = after_line_ending(bytes, at) {
        match (bytes[next - 1], next - at >= 2 && bytes[next - 2] == b'\r') {
            (b'\n', true) => crlf += 1,
            (b'\n', false) => lf += 1,
            _ => cr += 1,
        }
        at = next;
    }
    let line_ending = if lf >= crlf && lf >= cr {
        LineEnding::Lf
    } else if crlf >= cr {
        LineEnding::CrLf
    } else {
        LineEnding::Cr
    };
    Found {
        line_ending,
        mixed_endings: [lf, crlf, cr].iter().filter(|count| **count > 0).count() > 1,
        byte_order_mark: text.starts_with(BYTE_ORDER_MARK),
        last_line_ends: at > 0 && at == bytes.len(),
    }
}

/// A document: its text, held once, and its revision.
#[derive(Debug)]
pub struct Document {
    pub(super) text: String,
    pub(super) revision: u64,
    /// Where the last operations were applied, in bytes and in UTF-16 code units, oldest first.
    pub(super) remembered: VecDeque<(Applied, Applied)>,
    /// A place in the text whose position is known in bytes and in units: where the last
    /// operation ended. The next one is converted from here, without reading the whole text.
    pub(super) known: Known,
}

impl Document {
    /// Makes a document from the bytes of a file. The bytes become the text; they are not
    /// copied.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, DocumentError> {
        if bytes.len() > SIZE_LIMIT {
            return Err(DocumentError::TooLarge {
                size: bytes.len(),
                limit: SIZE_LIMIT,
            });
        }
        let text = String::from_utf8(bytes).map_err(|_| DocumentError::NotText)?;
        if text.as_bytes().contains(&0) {
            return Err(DocumentError::NotText);
        }
        Ok(Self {
            text,
            revision: 0,
            remembered: VecDeque::new(),
            known: Known::default(),
        })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn found(&self) -> Found {
        found_in(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::SIZE_LIMIT;

    fn found(text: &str) -> Found {
        found_in(text)
    }

    /// Protects T1: the text of a document is the bytes it was made from, with a byte-order
    /// mark, Windows line endings and a missing last line ending as they were found.
    #[test]
    fn a_document_is_the_bytes_it_was_made_from() {
        for text in [
            "",
            "a",
            "\u{feff}# T\r\n\r\nx",
            "a\rb\n\n",
            "🦌e\u{301}\n",
            "\ttab\n",
        ] {
            let document = Document::from_bytes(text.as_bytes().to_vec()).expect("a document");
            assert_eq!(document.text().as_bytes(), text.as_bytes());
            assert_eq!(document.revision(), 0);
        }
    }

    /// Protects T9 and the code `document_too_large`: more than 50 MB is no document, and the
    /// error carries the size and the limit. Exactly 50 MB is one.
    #[test]
    #[ignore = "slow"]
    fn more_than_the_size_limit_is_refused_with_the_numbers() {
        assert_eq!(SIZE_LIMIT, 52_428_800);
        let error = Document::from_bytes(vec![b'a'; SIZE_LIMIT + 1]).expect_err("too large");
        assert_eq!(
            error,
            DocumentError::TooLarge {
                size: SIZE_LIMIT + 1,
                limit: SIZE_LIMIT
            }
        );
        assert_eq!(error.code(), "document_too_large");
        // One line of 50 MB is a document.
        assert!(Document::from_bytes(vec![b'a'; SIZE_LIMIT]).is_ok());
    }

    /// Protects T9 and the code `not_a_text_document`: bytes that are not UTF-8, and text
    /// with a NUL in it, are no document.
    #[test]
    fn bytes_that_are_not_text_are_refused() {
        for bytes in [
            &[0xff, 0xfe, b'a'][..],
            &[b'a', 0xc3][..],
            &[0xed, 0xa0, 0x80][..],
            b"a\0b",
            &[0],
        ] {
            let error = Document::from_bytes(bytes.to_vec()).expect_err("not text");
            assert_eq!(error, DocumentError::NotText, "{bytes:?}");
            assert_eq!(error.code(), "not_a_text_document");
        }
    }

    /// Protects the owner's decision of 2026-12-29: an empty file is a document with nothing
    /// in it, not an error.
    #[test]
    fn zero_bytes_are_a_document() {
        let document = Document::from_bytes(Vec::new()).expect("a document");
        assert_eq!(document.text(), "");
        assert_eq!(
            document.found(),
            Found {
                line_ending: LineEnding::Lf,
                mixed_endings: false,
                byte_order_mark: false,
                last_line_ends: false
            }
        );
    }

    /// Protects T1: the line ending in use is the one that ends the most lines; among those
    /// that tie, and with none, the first of lf, crlf, cr.
    #[test]
    fn the_line_ending_in_use_is_the_one_that_ends_the_most_lines() {
        assert_eq!(found("a\nb\n").line_ending, LineEnding::Lf);
        assert_eq!(found("a\r\nb\r\n").line_ending, LineEnding::CrLf);
        assert_eq!(found("a\rb\r").line_ending, LineEnding::Cr);
        assert_eq!(found("a\r\nb\r\nc\n").line_ending, LineEnding::CrLf);
        assert_eq!(found("a\r\nb\nc\n").line_ending, LineEnding::Lf);
        // A tie between crlf and cr, with no lf at all: crlf.
        assert_eq!(found("a\r\nb\rc\r\nd\r").line_ending, LineEnding::CrLf);
        assert_eq!(found("a\r\nb\n").line_ending, LineEnding::Lf);
        assert_eq!(found("no ending").line_ending, LineEnding::Lf);
    }

    /// Protects T1: mixed endings, a byte-order mark and the ending of the last line are
    /// reported as they are.
    #[test]
    fn mixed_endings_a_byte_order_mark_and_the_last_line_are_reported() {
        assert!(!found("a\nb\n").mixed_endings);
        assert!(found("a\r\nb\n").mixed_endings);
        assert!(found("a\rb\n").mixed_endings);
        assert!(!found("a\r\nb\r\n").mixed_endings);

        assert!(found("\u{feff}a").byte_order_mark);
        assert!(!found("a\u{feff}").byte_order_mark);

        assert!(found("a\n").last_line_ends);
        assert!(found("a\r\n").last_line_ends);
        assert!(found("a\r").last_line_ends);
        assert!(!found("a\nb").last_line_ends);
        assert!(!found("").last_line_ends);
    }
}
