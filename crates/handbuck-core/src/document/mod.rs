//! The document model: a document is its text, parsing gives blocks that know where they sit
//! in it, and every change is an operation on a range. Specified in
//! `docs/spec/document-model.md`. All of it is pure: no file, no window, no clock.

mod blocks;
mod case;
mod compare;
mod difference;
mod merge;
mod operation;
mod order;
mod positions;
mod text;

pub use blocks::{Block, BlockKind, Fingerprint, Parsed, parse};
pub use case::run_edit_case;
pub use compare::{Answer, BlockKey, Compared, Comparison, Held, NewKeys, compare, hold};
pub use difference::difference;
pub use merge::{Conflict, Merged, merge};
pub use operation::{
    Applied, Author, Change, Operation, OperationError, OperationInUnits, Replacement, moved_over,
};
pub use positions::{LineColumn, PositionError, Positions, units_in};
pub use text::{Document, DocumentError, Found, LineEnding, found_in};

/// The largest document, in bytes: 50 MB.
pub const SIZE_LIMIT: usize = 50 * 1024 * 1024;
/// The deepest level a block may be at. A top-level block is at level 1.
pub const NESTING_LIMIT: usize = 100;
/// How many applied operations a document remembers, to move a late operation over them.
pub const OPERATIONS_REMEMBERED: usize = 1024;
