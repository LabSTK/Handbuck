//! Licences: a check that fails on a licence that is not on the allowed list, for crates and
//! for npm packages, and the `NOTICE` file, which lists what the app and the page contain.
//!
//! Both read the two lock files: through `cargo metadata` for every crate of the workspace,
//! through `cargo tree` for what one build contains, and `package-lock.json`. Nothing is
//! fetched.

use serde_json::Value;

use crate::building::WASM_TARGET;
use crate::dependencies;
use crate::tools::{Outcome, cargo, output, path};

/// The licences a dependency may have. Adding one is a decision for the owner
/// (`docs/adr/0002-licences-are-checked-by-the-xtask.md`).
const ALLOWED: [&str; 12] = [
    "Apache-2.0",
    "MIT",
    "MIT-0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "0BSD",
    "Unicode-3.0",
    "CC0-1.0",
    "Unlicense",
    // Copyleft for the files of the library itself only. Tauri's HTML and CSS parsing brings it.
    "MPL-2.0",
];
const ALLOWED_EXCEPTIONS: [&str; 1] = ["LLVM-exception"];

/// Whether a licence expression, as crates and packages state it, is satisfied by the allowed
/// list: with `OR` one side is enough, with `AND` both are needed.
pub fn allowed(expression: &str) -> bool {
    // Older crates write `MIT/Apache-2.0` for `MIT OR Apache-2.0`.
    let spaced = expression
        .replace('/', " OR ")
        .replace('(', " ( ")
        .replace(')', " ) ");
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let mut position = 0;
    matches!(either(&words, &mut position), Some(true)) && position == words.len()
}

/// `a OR b OR …`. `None` means the expression is not well formed.
fn either(words: &[&str], position: &mut usize) -> Option<bool> {
    let mut result = both(words, position)?;
    while words.get(*position) == Some(&"OR") {
        *position += 1;
        result |= both(words, position)?;
    }
    Some(result)
}

/// `a AND b AND …`
fn both(words: &[&str], position: &mut usize) -> Option<bool> {
    let mut result = one(words, position)?;
    while words.get(*position) == Some(&"AND") {
        *position += 1;
        result &= one(words, position)?;
    }
    Some(result)
}

/// One licence, with an exception or without, or an expression in brackets.
fn one(words: &[&str], position: &mut usize) -> Option<bool> {
    let word = *words.get(*position)?;
    *position += 1;
    match word {
        "(" => {
            let inner = either(words, position)?;
            (words.get(*position) == Some(&")")).then(|| *position += 1)?;
            Some(inner)
        }
        ")" | "OR" | "AND" | "WITH" => None,
        licence => {
            let mut result = ALLOWED.contains(&licence);
            if words.get(*position) == Some(&"WITH") {
                let exception = *words.get(*position + 1)?;
                *position += 2;
                result &= ALLOWED_EXCEPTIONS.contains(&exception);
            }
            Some(result)
        }
    }
}

/// One crate or package, as a lock file names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub licence: Option<String>,
}

/// The packages whose licence is missing or not allowed.
pub fn not_allowed(packages: &[Package]) -> Vec<&Package> {
    packages
        .iter()
        .filter(|package| !package.licence.as_deref().is_some_and(allowed))
        .collect()
}

/// What the two lock files hold.
struct Locked {
    /// Every crate of the workspace's lock file, for every system.
    crates: Vec<Package>,
    /// The crates the desktop app is linked from, on any of the three systems.
    crates_in_the_app: Vec<Package>,
    /// The crates the WebAssembly core is linked from.
    crates_in_the_page: Vec<Package>,
    /// Every npm package of the lock file.
    packages: Vec<Package>,
    /// The npm packages the interface is built from, in the app and in the page.
    packages_in_the_interface: Vec<Package>,
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn read_lock_files() -> Result<Locked, String> {
    let metadata: Value = serde_json::from_str(&output(
        "cargo metadata",
        cargo().args(["metadata", "--format-version", "1", "--locked"]),
    )?)
    .map_err(|error| format!("cargo metadata: {error}"))?;

    let mut crates: Vec<Package> = list(&metadata, "packages")
        .iter()
        .map(|package| Package {
            name: text(package, "name"),
            version: text(package, "version"),
            licence: package
                .get("license")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
        .collect();
    crates.sort();

    // What a build contains is asked of `cargo tree` for that package alone, for every system
    // the app is built for and for the one target of the page's core. `cargo metadata` above
    // resolves the workspace as one, and would name in both what only the xtask uses.
    let linked_into = |package: &str, target: &str| -> Result<Vec<Package>, String> {
        let mut linked: Vec<Package> = dependencies::linked_into(package, Some(target))?
            .into_iter()
            .filter(|one| !OUR_OWN.contains(&one.name.as_str()))
            .map(|one| Package {
                name: one.name,
                version: one.version,
                licence: one.licence,
            })
            .collect();
        linked.sort();
        linked.dedup();
        Ok(linked)
    };

    let lock_file = path(["package-lock.json"]);
    let lock: Value = serde_json::from_str(
        &std::fs::read_to_string(&lock_file)
            .map_err(|error| format!("{}: {error}", lock_file.display()))?,
    )
    .map_err(|error| format!("{}: {error}", lock_file.display()))?;
    let mut packages = Vec::new();
    let mut packages_in_the_interface = Vec::new();
    if let Some(entries) = lock.get("packages").and_then(Value::as_object) {
        for (location, entry) in entries {
            // Entries outside node_modules are this repository's own folders.
            let Some((_, name)) = location.rsplit_once("node_modules/") else {
                continue;
            };
            if entry.get("link").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let package = Package {
                name: name.to_string(),
                version: text(entry, "version"),
                licence: entry
                    .get("license")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            };
            let for_development = ["dev", "devOptional"]
                .iter()
                .any(|key| entry.get(*key).and_then(Value::as_bool) == Some(true));
            if !for_development {
                packages_in_the_interface.push(package.clone());
            }
            packages.push(package);
        }
    }
    packages.sort();
    packages_in_the_interface.sort();

    Ok(Locked {
        crates,
        crates_in_the_app: linked_into("handbuck-app", "all")?,
        crates_in_the_page: linked_into("handbuck-wasm", WASM_TARGET)?,
        packages,
        packages_in_the_interface,
    })
}

/// The crates of this repository, which `NOTICE` does not list as someone else's.
const OUR_OWN: [&str; 4] = ["handbuck-core", "handbuck-wasm", "handbuck-app", "xtask"];

fn notice(locked: &Locked) -> String {
    let mut text = String::from(
        "Handbuck\n\
         Copyright 2026 The Handbuck authors\n\
         \n\
         Handbuck is licensed under the Apache License, Version 2.0. See LICENSE.\n\
         \n\
         This file lists the software of other authors that Handbuck contains, with the licence\n\
         each is used under. It is written by `cargo xtask notice` from the two lock files, and\n\
         `cargo xtask check` fails when it is out of date. Where an entry offers a choice of\n\
         licences, Handbuck uses it under the first one that the list in xtask/src/licences.rs\n\
         allows.\n",
    );
    let sections = [
        (
            "The desktop app contains these crates. The list covers macOS, Windows and Linux; one\nsystem's app holds only those that system needs.",
            &locked.crates_in_the_app,
        ),
        (
            "The browser version contains these crates, as WebAssembly.",
            &locked.crates_in_the_page,
        ),
        (
            "The interface, in the desktop app and in the browser version, is built from these npm\npackages. A build holds only the parts of them it uses.",
            &locked.packages_in_the_interface,
        ),
    ];
    for (title, packages) in sections {
        text.push_str(&format!("\n{title}\n\n"));
        for package in packages.iter() {
            let licence = package.licence.as_deref().unwrap_or("no licence stated");
            text.push_str(&format!(
                "  {} {} ({licence})\n",
                package.name, package.version
            ));
        }
    }
    text
}

/// `cargo xtask notice`
pub fn write_notice() -> Outcome {
    let file = path(["NOTICE"]);
    std::fs::write(&file, notice(&read_lock_files()?))
        .map_err(|error| format!("{}: {error}", file.display()))?;
    println!("wrote {}", file.display());
    Ok(())
}

/// Part of `cargo xtask check`.
pub fn check() -> Outcome {
    let locked = read_lock_files()?;
    let mut problems: Vec<String> = Vec::new();
    for (kind, packages) in [("crate", &locked.crates), ("npm package", &locked.packages)] {
        for package in not_allowed(packages) {
            problems.push(format!(
                "the {kind} {} {} has a licence that is not on the allowed list: {}",
                package.name,
                package.version,
                package.licence.as_deref().unwrap_or("none stated"),
            ));
        }
    }
    let on_disk = std::fs::read_to_string(path(["NOTICE"])).unwrap_or_default();
    if on_disk != notice(&locked) {
        problems.push(String::from(
            "NOTICE is out of date. Run `cargo xtask notice`.",
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Protects the licence check: the expressions that crates and packages really use.
    #[test]
    fn licence_expressions() {
        for good in [
            "MIT",
            "Apache-2.0",
            "MIT OR Apache-2.0",
            "MIT/Apache-2.0",
            "Apache-2.0 / MIT",
            "BSD-3-Clause AND MIT",
            "(MIT OR Apache-2.0) AND Unicode-3.0",
            "Apache-2.0 WITH LLVM-exception",
            "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
            "MIT OR Apache-2.0 OR LGPL-2.1-or-later",
            "GPL-3.0-only OR MIT",
        ] {
            assert!(allowed(good), "{good} must be allowed");
        }
        for bad in [
            "GPL-3.0-only",
            "MIT AND GPL-3.0-only",
            "(MIT OR Apache-2.0) AND AGPL-3.0-only",
            "Apache-2.0 WITH Classpath-exception-2.0",
            "LGPL-2.1-or-later",
            "",
            "MIT OR",
            "(MIT",
            "MIT Apache-2.0",
        ] {
            assert!(!allowed(bad), "{bad} must not be allowed");
        }
    }

    /// Protects the rule about dependencies (finding 6 of the review of 0.1.0): `NOTICE` lists
    /// what a build contains. `ts-rs` only generates the message types, so the lists made from
    /// the real lock file name it neither in the app nor in the page.
    #[test]
    fn the_lists_of_the_real_lock_file_do_not_name_the_type_generator() {
        let locked = read_lock_files().expect("the lock files can be read");
        let names = |packages: &[Package]| -> Vec<String> {
            packages
                .iter()
                .map(|package| package.name.clone())
                .collect()
        };
        let in_the_app = names(&locked.crates_in_the_app);
        let in_the_page = names(&locked.crates_in_the_page);
        // The lists are real: each names what its build cannot be without.
        assert!(in_the_app.contains(&"tauri".to_string()), "{in_the_app:?}");
        assert!(
            in_the_page.contains(&"wasm-bindgen".to_string()),
            "{in_the_page:?}"
        );
        assert!(
            !in_the_app.contains(&"ts-rs".to_string()),
            "the app: {in_the_app:?}"
        );
        assert!(
            !in_the_page.contains(&"ts-rs".to_string()),
            "the page: {in_the_page:?}"
        );
        // A macro runs while compiling and is in no build.
        assert!(
            !in_the_page.contains(&"serde_derive".to_string()),
            "{in_the_page:?}"
        );
        // Every crate of the workspace is still held to the allowed list, `ts-rs` included.
        assert!(names(&locked.crates).contains(&"ts-rs".to_string()));
    }

    /// Protects the licence check: a crate or package with a licence that is not on the list, or
    /// with none stated, fails it.
    #[test]
    fn a_planted_licence_fails_the_check() {
        let package = |name: &str, licence: Option<&str>| Package {
            name: name.into(),
            version: "1.0.0".into(),
            licence: licence.map(str::to_string),
        };
        let packages = [
            package("fine", Some("MIT OR Apache-2.0")),
            package("planted", Some("GPL-3.0-only")),
            package("silent", None),
        ];
        let names: Vec<&str> = not_allowed(&packages)
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(names, ["planted", "silent"]);
    }
}
