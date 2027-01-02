//! Conformance cases: what a document, a request or an edit must give, as files anyone can run.
//!
//! A case names its kind and carries its input and the bytes that must come out. This module is
//! the part both builds of the core share: [`produce`] turns a case's input into the core's
//! output, and [`run`] compares. Reading the case files is left to the caller, because the core
//! reaches no file by itself: natively the tests of this crate read them, and for the
//! WebAssembly core a script hands them to the page in Chrome. The format is specified in
//! `docs/spec/conformance.md`.

/// One case: its name, its kind, its input and the bytes that must result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub name: String,
    pub kind: String,
    pub input: Vec<u8>,
    pub expected: Vec<u8>,
}

/// Why a case did not pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The subject does not know this kind of case.
    UnknownKind { name: String, kind: String },
    /// The subject gave other bytes than the case expects.
    Different {
        name: String,
        expected: Vec<u8>,
        actual: Vec<u8>,
    },
}

/// The kinds of case the core answers.
pub fn produce(kind: &str, input: &[u8]) -> Option<Vec<u8>> {
    match kind {
        "request" => {
            let request = String::from_utf8_lossy(input);
            Some(crate::bridge::handle_json(&request).into_bytes())
        }
        "edit" => Some(crate::document::run_edit_case(input)),
        "render" | "render_captions" | "outline" => Some(crate::profile::run_case(kind, input)),
        _ => None,
    }
}

/// Runs the cases against a subject and returns the failures, in the order of the cases.
/// The subject is handed in so that the runner's own tests can run it on a stand-in.
pub fn run(cases: &[Case], subject: impl Fn(&str, &[u8]) -> Option<Vec<u8>>) -> Vec<Failure> {
    cases
        .iter()
        .filter_map(|case| match subject(&case.kind, &case.input) {
            None => Some(Failure::UnknownKind {
                name: case.name.clone(),
                kind: case.kind.clone(),
            }),
            Some(actual) if actual != case.expected => Some(Failure::Different {
                name: case.name.clone(),
                expected: case.expected.clone(),
                actual,
            }),
            Some(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for the core: the kind "upper" gives the input in capital letters.
    fn stand_in(kind: &str, input: &[u8]) -> Option<Vec<u8>> {
        (kind == "upper").then(|| input.to_ascii_uppercase())
    }

    fn case(name: &str, kind: &str, input: &str, expected: &str) -> Case {
        Case {
            name: name.into(),
            kind: kind.into(),
            input: input.as_bytes().to_vec(),
            expected: expected.as_bytes().to_vec(),
        }
    }

    /// Protects the conformance runner: a case whose bytes agree passes.
    #[test]
    fn a_case_that_agrees_passes() {
        assert_eq!(
            run(&[case("a", "upper", "deer", "DEER")], stand_in),
            Vec::new()
        );
    }

    /// Protects the conformance runner: one differing byte is a failure that carries both sides.
    #[test]
    fn a_case_that_differs_fails_with_both_sides() {
        let failures = run(
            &[
                case("a", "upper", "deer", "DEER"),
                case("b", "upper", "deer", "DEER\n"),
            ],
            stand_in,
        );
        assert_eq!(
            failures,
            vec![Failure::Different {
                name: "b".into(),
                expected: b"DEER\n".to_vec(),
                actual: b"DEER".to_vec(),
            }]
        );
    }

    /// Protects the conformance runner: a kind the subject does not know fails; it is not skipped.
    #[test]
    fn an_unknown_kind_fails() {
        assert_eq!(
            run(&[case("a", "lower", "DEER", "deer")], stand_in),
            vec![Failure::UnknownKind {
                name: "a".into(),
                kind: "lower".into()
            }]
        );
    }

    /// Protects the kind "edit": the core applies the operations of a case to its document and
    /// gives the bytes, or says which operation it refused and why.
    #[test]
    fn the_core_answers_edit_cases() {
        let edit = |input: &str| {
            String::from_utf8(produce("edit", input.as_bytes()).expect("the kind is known"))
                .expect("text")
        };
        let operation = r#"{"start":1,"end":2,"text":"B","author":"you","revision":0}"#;
        assert_eq!(
            edit(&format!(
                r#"{{"document":"abc","operations":[{operation}]}}"#
            )),
            "aBc"
        );
        assert_eq!(
            edit(&format!(
                r#"{{"document":"abc","operations":[{operation},{operation}]}}"#
            )),
            "refused 1 operation_overlaps_a_later_change"
        );
        assert_eq!(
            edit(
                r#"{"document":"abc","operations":[{"start":1,"end":9,"text":"","author":"you","revision":0}]}"#
            ),
            "refused 0 position_out_of_range"
        );
        assert_eq!(
            edit(r#"{"document":"a\u0000","operations":[]}"#),
            "refused document not_a_text_document"
        );
        assert_eq!(edit(r#"{"document":"abc"}"#), "bad_case");
        assert_eq!(edit("not JSON"), "bad_case");
    }

    /// Protects the kind "request": the core answers a request as the `Bridge` would.
    #[test]
    fn the_core_answers_request_cases() {
        assert_eq!(
            produce("request", br#"{"type":"nonsense"}"#),
            Some(br#"{"type":"error","code":"bad_request"}"#.to_vec())
        );
        assert_eq!(produce("no_such_kind", b""), None);
    }
}
