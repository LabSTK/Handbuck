//! Runs the conformance cases of `conformance/cases/` against the native core. The WebAssembly
//! core runs the same files in Chrome (`tests/built/conformance.test.mjs`), which is how the
//! desktop app and the browser version are shown to agree.

use std::path::{Path, PathBuf};

use handbuck_core::conformance::{Case, produce, run};

fn cases_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("conformance")
        .join("cases")
}

/// The one file of a case whose name starts with `stem.`.
fn the_file(folder: &Path, name: &str, stem: &str) -> Result<Vec<u8>, String> {
    let prefix = format!("{stem}.");
    let mut matching: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(|error| format!("{}: {error}", folder.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix))
        })
        .collect();
    if matching.len() != 1 {
        return Err(format!("case {name}: expected one file named {stem}.*"));
    }
    let file = matching.remove(0);
    std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))
}

/// The kind of a case, from its `case.json`. The file must also say what the case protects.
/// The runner in Node refuses the same cases with the same words.
fn the_kind(folder: &Path, name: &str) -> Result<String, String> {
    let text = std::fs::read(folder.join("case.json"))
        .map_err(|_| format!("case {name}: there is no case.json"))?;
    let described: serde_json::Value =
        serde_json::from_slice(&text).map_err(|_| format!("case {name}: case.json is not JSON"))?;
    let kind = described["kind"]
        .as_str()
        .ok_or_else(|| format!("case {name}: case.json names no kind"))?;
    if !described["protects"]
        .as_str()
        .is_some_and(|protects| !protects.trim().is_empty())
    {
        return Err(format!(
            "case {name}: case.json does not say what the case protects"
        ));
    }
    Ok(kind.to_string())
}

/// Every case in a folder, by name: its kind, its input and the bytes that must result.
fn read_cases(folder: &Path) -> Result<Vec<Case>, String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map_err(|error| format!("{}: {error}", folder.display()))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let case = folder.join(&name);
            Ok(Case {
                kind: the_kind(&case, &name)?,
                input: the_file(&case, &name, "input")?,
                expected: the_file(&case, &name, "expected")?,
                name,
            })
        })
        .collect()
}

/// A folder of cases made for one test, and removed when the test is over.
struct MadeCases(PathBuf);

impl MadeCases {
    fn new(test: &str, files: &[(&str, &str)]) -> Self {
        let folder = std::env::temp_dir().join(format!(
            "handbuck-conformance-{}-{test}",
            std::process::id()
        ));
        let case = folder.join("a");
        std::fs::create_dir_all(&case)
            .unwrap_or_else(|error| panic!("{}: {error}", case.display()));
        for (name, content) in files {
            std::fs::write(case.join(name), content)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        }
        Self(folder)
    }
}

impl Drop for MadeCases {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Protects the test rules (finding 10 of the review of 0.1.0): every case says what it
/// protects. A case that does not is an error, not a case that runs.
#[test]
fn a_case_that_does_not_say_what_it_protects_is_an_error() {
    for (number, described) in [
        r#"{ "kind": "request" }"#,
        r#"{ "kind": "request", "protects": "" }"#,
        r#"{ "kind": "request", "protects": 7 }"#,
    ]
    .into_iter()
    .enumerate()
    {
        let made = MadeCases::new(
            &format!("protects-{number}"),
            &[
                ("case.json", described),
                ("input.json", "{}"),
                ("expected.json", "{}"),
            ],
        );
        assert_eq!(
            read_cases(&made.0),
            Err("case a: case.json does not say what the case protects".to_string()),
            "{described}"
        );
    }
}

/// Protects the agreement of the two runners (finding 10 of the review of 0.1.0): a case is
/// described by the file `case.json` and by no other file whose name starts with `case.`.
#[test]
fn a_case_described_by_another_file_than_case_json_is_an_error() {
    let made = MadeCases::new(
        "another-file",
        &[
            (
                "case.txt",
                r#"{ "kind": "request", "protects": "the runner" }"#,
            ),
            ("input.json", "{}"),
            ("expected.json", "{}"),
        ],
    );
    assert_eq!(
        read_cases(&made.0),
        Err("case a: there is no case.json".to_string())
    );
}

/// Protects the agreement of the two builds of the core: every conformance case passes on the
/// native core.
#[test]
fn the_native_core_passes_every_conformance_case() {
    let cases = read_cases(&cases_folder()).unwrap_or_else(|error| panic!("{error}"));
    assert!(!cases.is_empty(), "no conformance cases were found");
    let failures = run(&cases, produce);
    assert!(failures.is_empty(), "{failures:#?}");
}
