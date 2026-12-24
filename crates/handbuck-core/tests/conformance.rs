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
fn the_file(folder: &Path, stem: &str) -> Vec<u8> {
    let prefix = format!("{stem}.");
    let mut matching: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix))
        })
        .collect();
    assert_eq!(
        matching.len(),
        1,
        "{}: expected one file named {stem}.*",
        folder.display()
    );
    let file = matching.remove(0);
    std::fs::read(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
}

fn read_cases() -> Vec<Case> {
    let folder = cases_folder();
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let case = folder.join(&name);
            let described: serde_json::Value = serde_json::from_slice(&the_file(&case, "case"))
                .unwrap_or_else(|error| panic!("{name}/case.json: {error}"));
            let kind = described["kind"]
                .as_str()
                .unwrap_or_else(|| panic!("{name}/case.json names no kind"));
            Case {
                name,
                kind: kind.to_string(),
                input: the_file(&case, "input"),
                expected: the_file(&case, "expected"),
            }
        })
        .collect()
}

/// Protects the agreement of the two builds of the core: every conformance case passes on the
/// native core.
#[test]
fn the_native_core_passes_every_conformance_case() {
    let cases = read_cases();
    assert!(!cases.is_empty(), "no conformance cases were found");
    let failures = run(&cases, produce);
    assert!(failures.is_empty(), "{failures:#?}");
}
