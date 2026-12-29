//! Edit cases: a document and operations in the form they have across the `Bridge`, and the
//! bytes that must result. See "Edit cases" in `docs/spec/document-model.md`.

use serde::Deserialize;

use super::operation::OperationInUnits;
use super::text::Document;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditCase {
    document: String,
    operations: Vec<OperationInUnits>,
}

/// Runs the input of a conformance case of the kind `edit` and gives what must be compared
/// with its expected bytes.
pub fn run_edit_case(input: &[u8]) -> Vec<u8> {
    let Ok(case) = serde_json::from_slice::<EditCase>(input) else {
        return b"bad_case".to_vec();
    };
    let mut document = match Document::from_bytes(case.document.into_bytes()) {
        Ok(document) => document,
        Err(error) => return format!("refused document {}", error.code()).into_bytes(),
    };
    for (number, operation) in case.operations.iter().enumerate() {
        if let Err(error) = document.apply_in_units(operation) {
            return format!("refused {number} {}", error.code()).into_bytes();
        }
    }
    document.text().as_bytes().to_vec()
}
