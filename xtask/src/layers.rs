//! The layer rules of the repository, as checks that fail.
//!
//! 1. The core does not depend on Tauri, and names the file system, the network or another
//!    program only in `files/`.
//! 2. Nothing in `ui/` outside `src/bridge/` imports Tauri.
//! 3. The interface puts no HTML on the page itself. Only `ui/src/rendered/core-html.ts` may,
//!    and it is given HTML made by the core's renderer.
//! 4. The desktop app links none of the network clients named below, on the system it is built
//!    on, and the shell's own source names no network interface of the standard library.
//! 5. Neither the app, on any system, nor the page's core is linked from `ts-rs`, which only
//!    generates the message types.
//!
//! The rules read the source as text. That is blunt on purpose: a rule that a comment can trip
//! is cheaper than a rule that a clever import can pass.
//!
//! How the text is read:
//!
//! - `//` starts a comment only at the start of a line or after white space, and only when
//!   every quote before it on the line is closed. An address such as `'https://example.com'` is
//!   therefore not a comment, and what follows it is read. Where this is unsure it reads more,
//!   never less. Block comments and the text of strings are read as code.
//! - Rule 1 does not depend on how a path is spelled. `fs`, `net` and `process` fail as a part
//!   of any path that starts at `std` or `tokio`, also inside a `use std::{…}` list over
//!   several lines. So do `use std::*` and `std` under another name, with which `fs::read`
//!   would need no such path. The methods of a path that read the disk need no import at all,
//!   so their names fail after `.` or `::`, whatever they are called on.
//!
//! What a text rule cannot see: a crate that reads files or opens connections by itself, used
//! from the core or from the shell, passes rules 1 and 4 unless rule 4 names it. The
//! dependencies are few and are read when one is added (`AGENTS.md`, "Dependencies").

use crate::building::WASM_TARGET;
use crate::dependencies;
use crate::tools::{Outcome, cargo, files_under, output, path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub file: String,
    pub line: usize,
    pub rule: &'static str,
    pub found: &'static str,
}

const CORE_HAS_NO_TAURI: &str = "the core does not depend on Tauri";
const CORE_REACHES_FILES_ONLY_THROUGH_FILES: &str =
    "the core names the file system, the network and other programs only in files/";
const TAURI_ONLY_BEHIND_BRIDGE: &str = "only ui/src/bridge/ imports Tauri";
const ONLY_THE_CORES_HTML: &str = "only ui/src/rendered/core-html.ts puts HTML on the page";

const APP_HAS_NO_NETWORK_CLIENT: &str = "the desktop app links no network client";
const SHELL_NAMES_NO_NETWORK: &str = "the shell's own source names no network interface";
const NO_BUILD_HOLDS_THE_TYPE_GENERATOR: &str =
    "ts-rs only generates the message types and is in no build of the app or the page";
const NETWORK_CLIENTS: [&str; 14] = [
    "reqwest",
    "hyper",
    "ureq",
    "curl",
    "isahc",
    "attohttpc",
    "surf",
    "tungstenite",
    "tokio-tungstenite",
    "rustls",
    "native-tls",
    "openssl",
    "socket2",
    "mio",
];

const SHELL_SOURCE: &str = "app/src-tauri/src/";
const CORE_SOURCE: &str = "crates/handbuck-core/src/";
const CORE_FILES: &str = "crates/handbuck-core/src/files/";
const UI: &str = "ui/";
const UI_SOURCE: &str = "ui/src/";
const UI_BRIDGE: &str = "ui/src/bridge/";
const THE_ONE_HTML_SINK: &str = "ui/src/rendered/core-html.ts";

const TAURI_IN_RUST: [&str; 4] = ["tauri::", "tauri_", "wry::", "tao::"];
/// A part of a path that may not be named: the crate the path starts at, the part, and what a
/// violation calls it. `*` stands for a glob import of the whole crate and `as` for the crate
/// under another name.
type ForbiddenPart = (&'static str, &'static str, &'static str);
/// The shell may write the harness's report and leave the program, so only the network is
/// forbidden there.
const NETWORK: [ForbiddenPart; 6] = [
    ("std", "net", "std::net"),
    ("std", "*", "std::*"),
    ("std", "as", "std as"),
    ("tokio", "net", "tokio::net"),
    ("tokio", "*", "tokio::*"),
    ("tokio", "as", "tokio as"),
];
const FILES_NETWORK_AND_PROGRAMS: [ForbiddenPart; 10] = [
    ("std", "fs", "std::fs"),
    ("std", "net", "std::net"),
    ("std", "process", "std::process"),
    ("std", "*", "std::*"),
    ("std", "as", "std as"),
    ("tokio", "fs", "tokio::fs"),
    ("tokio", "net", "tokio::net"),
    ("tokio", "process", "tokio::process"),
    ("tokio", "*", "tokio::*"),
    ("tokio", "as", "tokio as"),
];
/// The methods of `std::path::Path` that read the disk. They need no import.
const DISK_METHODS_OF_A_PATH: [&str; 10] = [
    "exists",
    "try_exists",
    "is_file",
    "is_dir",
    "is_symlink",
    "metadata",
    "symlink_metadata",
    "read_dir",
    "read_link",
    "canonicalize",
];
const TAURI_IN_THE_INTERFACE: [&str; 2] = ["@tauri-apps", "__TAURI"];
const HTML_SINKS: [&str; 11] = [
    "innerHTML",
    "outerHTML",
    "insertAdjacentHTML",
    "document.write",
    "{@html",
    "dangerouslySetInnerHTML",
    "createContextualFragment",
    "DOMParser",
    "srcdoc",
    "setHTMLUnsafe",
    "parseHTMLUnsafe",
];
const INTERFACE_SOURCE: [&str; 6] = [".ts", ".tsx", ".js", ".mjs", ".html", ".css"];

/// The part of a line that is code: everything before a comment. See the header for when `//`
/// starts one. `quotes` are the characters that open and close a string in this language.
fn code_of<'a>(line: &'a str, quotes: &[char]) -> &'a str {
    let mut from = 0;
    while let Some(found) = line[from..].find("//") {
        let at = from + found;
        let before = &line[..at];
        let after_space = before.chars().next_back().is_none_or(char::is_whitespace);
        let quotes_are_closed = quotes
            .iter()
            .all(|quote| before.matches(*quote).count() % 2 == 0);
        if after_space && quotes_are_closed {
            return before;
        }
        from = at + 2;
    }
    line
}

/// In Rust `'` also starts a lifetime, so only `"` is counted there.
const QUOTES_IN_RUST: [char; 1] = ['"'];
const QUOTES_IN_THE_INTERFACE: [char; 3] = ['"', '\'', '`'];

/// One piece of Rust source, as far as the rules need to tell pieces apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Piece<'a> {
    Name(&'a str),
    /// `::`
    PathSeparator,
    Other(char),
}

/// The pieces of Rust source, each with the number of its line. Comments are left out.
fn pieces(text: &str) -> Vec<(usize, Piece<'_>)> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = code_of(line, &QUOTES_IN_RUST);
        let mut rest = code.char_indices().peekable();
        while let Some((start, character)) = rest.next() {
            let piece = if character.is_alphabetic() || character == '_' {
                let mut end = start + character.len_utf8();
                while let Some((next, following)) = rest.peek().copied()
                    && (following.is_alphanumeric() || following == '_')
                {
                    end = next + following.len_utf8();
                    rest.next();
                }
                // `r#fs` is the name `fs`.
                if &code[start..end] == "r" && code[end..].starts_with('#') {
                    rest.next();
                    continue;
                }
                Piece::Name(&code[start..end])
            } else if character == ':' && rest.peek().is_some_and(|(_, next)| *next == ':') {
                rest.next();
                Piece::PathSeparator
            } else if character.is_whitespace() {
                continue;
            } else {
                Piece::Other(character)
            };
            found.push((index + 1, piece));
        }
    }
    found
}

/// Every forbidden part of a path that starts at one of the crates the list names, wherever the
/// path stands and however it is spelled: `std::fs::read`, `use std::{io, fs};`, a list over
/// several lines, `use std::*`, `use std as other`.
fn forbidden_parts_of_paths(
    pieces: &[(usize, Piece<'_>)],
    forbidden: &[ForbiddenPart],
) -> Vec<(usize, &'static str)> {
    let named = |root: &str, part: &str| {
        forbidden
            .iter()
            .find(|(of, forbidden_part, _)| *of == root && *forbidden_part == part)
            .map(|(_, _, name)| *name)
    };
    let piece = |at: usize| pieces.get(at).map(|(_, piece)| *piece);
    let mut found = Vec::new();
    for (start, (line, first)) in pieces.iter().enumerate() {
        let Piece::Name(root) = *first else { continue };
        if !forbidden.iter().any(|(of, _, _)| *of == root) {
            continue;
        }
        if piece(start + 1) == Some(Piece::Name("as")) {
            found.extend(named(root, "as").map(|name| (*line, name)));
            continue;
        }
        if piece(start + 1) != Some(Piece::PathSeparator) {
            continue;
        }
        // What follows `root::` is one part after another, or a list in braces, which may hold
        // lists of its own. `depth` counts the braces that are open.
        let mut at = start + 2;
        let mut depth = 0usize;
        while let Some((line, next)) = pieces.get(at).copied() {
            let before = piece(at - 1);
            let starts_an_entry =
                matches!(before, Some(Piece::Other('{')) | Some(Piece::Other(','))) && depth == 1
                    || at == start + 2;
            match next {
                Piece::Other('{') => depth += 1,
                Piece::Other('}') if depth > 1 => depth -= 1,
                Piece::Other('}') => break,
                Piece::Other('*') if starts_an_entry => {
                    found.extend(named(root, "*").map(|name| (line, name)));
                }
                Piece::Name("self")
                    if starts_an_entry && piece(at + 1) == Some(Piece::Name("as")) =>
                {
                    found.extend(named(root, "as").map(|name| (line, name)));
                }
                // `io::Read as _`: the name after `as` is a new one, and no part of the path.
                Piece::Name("as") => at += 1,
                Piece::Name(part) => {
                    found.extend(named(root, part).map(|name| (line, name)));
                    // Outside a list, a path ends where no `::` follows.
                    if depth == 0 && piece(at + 1) != Some(Piece::PathSeparator) {
                        break;
                    }
                }
                Piece::PathSeparator => {}
                Piece::Other(',') | Piece::Other('*') if depth > 0 => {}
                Piece::Other(_) => break,
            }
            at += 1;
        }
    }
    found
}

/// Every name of a method of a path that reads the disk, after `.` or `::`.
fn disk_methods_of_a_path(pieces: &[(usize, Piece<'_>)]) -> Vec<(usize, &'static str)> {
    pieces
        .windows(2)
        .filter_map(|pair| {
            let (line, Piece::Name(name)) = pair[1] else {
                return None;
            };
            let after_a_value = matches!(pair[0].1, Piece::Other('.') | Piece::PathSeparator);
            let method = DISK_METHODS_OF_A_PATH
                .iter()
                .find(|method| **method == name)?;
            after_a_value.then_some((line, *method))
        })
        .collect()
}

/// The violations in one file. `file` is relative to the repository, with `/` between its parts.
pub fn check_file(file: &str, text: &str) -> Vec<Violation> {
    let mut words: Vec<(&'static str, &[&'static str])> = Vec::new();
    let mut quotes: &[char] = &QUOTES_IN_THE_INTERFACE;
    // Found by reading the pieces of the file: the line, the rule and what was found.
    let mut found: Vec<(usize, &'static str, &'static str)> = Vec::new();
    if file.starts_with(CORE_SOURCE) && file.ends_with(".rs") {
        quotes = &QUOTES_IN_RUST;
        words.push((CORE_HAS_NO_TAURI, &TAURI_IN_RUST));
        if !file.starts_with(CORE_FILES) {
            let pieces = pieces(text);
            let rule = CORE_REACHES_FILES_ONLY_THROUGH_FILES;
            found.extend(
                forbidden_parts_of_paths(&pieces, &FILES_NETWORK_AND_PROGRAMS)
                    .into_iter()
                    .chain(disk_methods_of_a_path(&pieces))
                    .map(|(line, name)| (line, rule, name)),
            );
        }
    } else if file.starts_with(SHELL_SOURCE) && file.ends_with(".rs") {
        quotes = &QUOTES_IN_RUST;
        found.extend(
            forbidden_parts_of_paths(&pieces(text), &NETWORK)
                .into_iter()
                .map(|(line, name)| (line, SHELL_NAMES_NO_NETWORK, name)),
        );
    } else if file.starts_with(UI) && INTERFACE_SOURCE.iter().any(|ending| file.ends_with(ending)) {
        if !file.starts_with(UI_BRIDGE) {
            words.push((TAURI_ONLY_BEHIND_BRIDGE, &TAURI_IN_THE_INTERFACE));
        }
        if file.starts_with(UI_SOURCE) && file != THE_ONE_HTML_SINK {
            words.push((ONLY_THE_CORES_HTML, &HTML_SINKS));
        }
    }

    for (index, line) in text.lines().enumerate() {
        let code = code_of(line, quotes);
        for (rule, forbidden) in &words {
            if let Some(word) = forbidden.iter().find(|word| code.contains(**word)) {
                found.push((index + 1, rule, word));
            }
        }
    }
    // One violation for a rule on a line is enough to find it.
    found.sort_by_key(|(line, _, _)| *line);
    found.dedup_by_key(|(line, rule, _)| (*line, *rule));
    found
        .into_iter()
        .map(|(line, rule, found)| Violation {
            file: file.to_string(),
            line,
            rule,
            found,
        })
        .collect()
}

/// The violations in a list of crates the core depends on, directly or not.
pub fn check_core_dependencies(names: &[String]) -> Vec<Violation> {
    names
        .iter()
        .filter_map(|name| {
            let found = match name.as_str() {
                "wry" => "wry",
                "tao" => "tao",
                name if name == "tauri" || name.starts_with("tauri-") => "tauri",
                _ => return None,
            };
            Some(Violation {
                file: "crates/handbuck-core/Cargo.toml".to_string(),
                line: 1,
                rule: CORE_HAS_NO_TAURI,
                found,
            })
        })
        .collect()
}

/// The violations in a list of crates the desktop app is linked from on this system.
pub fn check_app_dependencies(names: &[String]) -> Vec<Violation> {
    NETWORK_CLIENTS
        .iter()
        .filter(|client| names.iter().any(|name| name == *client))
        .map(|client| Violation {
            file: "app/src-tauri/Cargo.toml".to_string(),
            line: 1,
            rule: APP_HAS_NO_NETWORK_CLIENT,
            found: client,
        })
        .collect()
}

/// The violations in a list of crates that a build which ships is linked from: the app on any
/// system, or the page's core.
pub fn check_shipped_dependencies(manifest: &str, names: &[String]) -> Vec<Violation> {
    names
        .iter()
        .filter(|name| name.as_str() == "ts-rs")
        .map(|_| Violation {
            file: manifest.to_string(),
            line: 1,
            rule: NO_BUILD_HOLDS_THE_TYPE_GENERATOR,
            found: "ts-rs",
        })
        .collect()
}

/// Part of `cargo xtask check`.
pub fn check() -> Outcome {
    let mut violations = Vec::new();
    for (file, on_disk) in files_under(&path(["crates", "handbuck-core", "src"]), &[])
        .into_iter()
        .chain(files_under(&path(["app", "src-tauri", "src"]), &[]))
        .chain(files_under(
            &path(["ui"]),
            &[
                "node_modules",
                "dist-app",
                "dist-web",
                "dist-app-release",
                "dist-web-release",
                "wasm",
            ],
        ))
    {
        if let Ok(text) = std::fs::read_to_string(&on_disk) {
            violations.extend(check_file(&file, &text));
        }
    }
    violations.extend(check_core_dependencies(&dependencies(
        "handbuck-core",
        "normal,build",
    )?));
    violations.extend(check_app_dependencies(&linked_into("handbuck-app", None)?));
    violations.extend(check_shipped_dependencies(
        "app/src-tauri/Cargo.toml",
        &linked_into("handbuck-app", Some("all"))?,
    ));
    violations.extend(check_shipped_dependencies(
        "crates/handbuck-wasm/Cargo.toml",
        &linked_into("handbuck-wasm", Some(WASM_TARGET))?,
    ));
    if violations.is_empty() {
        return Ok(());
    }
    let lines: Vec<String> = violations
        .iter()
        .map(|v| {
            format!(
                "{}:{}: `{}` breaks the rule: {}",
                v.file, v.line, v.found, v.rule
            )
        })
        .collect();
    Err(lines.join("\n"))
}

/// The names of the crates a package is linked from, without the macros: on this system, on
/// every system (`all`), or for one target.
fn linked_into(package: &str, target: Option<&str>) -> Result<Vec<String>, String> {
    Ok(dependencies::linked_into(package, target)?
        .into_iter()
        .map(|one| one.name)
        .collect())
}

/// The names of every crate a package depends on, on this system, as Cargo resolved them.
fn dependencies(package: &str, edges: &str) -> Result<Vec<String>, String> {
    let text = output(
        "cargo tree",
        cargo().args([
            "tree",
            "--locked",
            "--package",
            package,
            "--edges",
            edges,
            "--prefix",
            "none",
        ]),
    )?;
    Ok(text
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(file: &str, text: &str) -> Vec<&'static str> {
        check_file(file, text)
            .into_iter()
            .map(|violation| violation.rule)
            .collect()
    }

    /// Protects layer rule 1: a Tauri import planted in the core fails the check.
    #[test]
    fn tauri_planted_in_the_core_fails() {
        let planted = "use serde::Serialize;\nuse tauri::Manager;\n";
        assert_eq!(
            check_file("crates/handbuck-core/src/project/mod.rs", planted),
            vec![Violation {
                file: "crates/handbuck-core/src/project/mod.rs".into(),
                line: 2,
                rule: CORE_HAS_NO_TAURI,
                found: "tauri::",
            }]
        );
    }

    /// Protects layer rule 1: Tauri as a dependency of the core fails the check, also when it
    /// comes in through another crate.
    #[test]
    fn tauri_planted_in_the_cores_dependencies_fails() {
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(
            check_core_dependencies(&names(&["handbuck-core", "serde", "serde_json"])),
            vec![]
        );
        for planted in ["tauri", "tauri-utils", "wry", "tao"] {
            let found = check_core_dependencies(&names(&["handbuck-core", "serde", planted]));
            assert_eq!(found.len(), 1, "{planted}");
            assert_eq!(found[0].rule, CORE_HAS_NO_TAURI);
        }
    }

    /// Protects T7 and layer rule 4: a network client among the crates of the desktop app fails
    /// the check.
    #[test]
    fn a_network_client_planted_in_the_app_fails() {
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(
            check_app_dependencies(&names(&["tauri", "wry", "http", "serde"])),
            vec![]
        );
        for planted in ["reqwest", "hyper", "rustls"] {
            let found = check_app_dependencies(&names(&["tauri", planted]));
            assert_eq!(found.len(), 1, "{planted}");
            assert_eq!(found[0].rule, APP_HAS_NO_NETWORK_CLIENT);
        }
    }

    /// Protects T7 and layer rule 4 (finding 2 of the review of 0.1.0): the shell's own source
    /// names no network interface, in any spelling. The file system and leaving the program
    /// stay allowed there.
    #[test]
    fn the_network_planted_in_the_shell_fails() {
        for (planted, found) in [
            (
                "fn call() { let _ = std::net::TcpStream::connect(\"example.com:80\"); }\n",
                "std::net",
            ),
            ("use std::{fs, net::UdpSocket};\n", "std::net"),
            ("use std::os::unix::net::UnixStream;\n", "std::net"),
            ("use tokio::net::TcpListener;\n", "tokio::net"),
            ("use std::*;\n", "std::*"),
            ("use std as standard;\n", "std as"),
        ] {
            for file in ["app/src-tauri/src/main.rs", "app/src-tauri/src/harness.rs"] {
                assert_eq!(
                    check_file(file, planted)
                        .into_iter()
                        .map(|violation| (violation.rule, violation.found))
                        .collect::<Vec<_>>(),
                    vec![(SHELL_NAMES_NO_NETWORK, found)],
                    "{planted}"
                );
            }
        }
        assert_eq!(
            rules(
                "app/src-tauri/src/harness.rs",
                "use std::fs::OpenOptions;\nuse std::path::PathBuf;\nfn leave() { std::process::exit(0) }\n"
            ),
            Vec::<&str>::new()
        );
    }

    /// Protects the rule about dependencies (finding 6 of the review of 0.1.0): `ts-rs` only
    /// generates the message types. Among the crates of the app or of the page it fails the
    /// check.
    #[test]
    fn the_type_generator_planted_in_a_build_fails() {
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        for manifest in [
            "app/src-tauri/Cargo.toml",
            "crates/handbuck-wasm/Cargo.toml",
        ] {
            assert_eq!(
                check_shipped_dependencies(manifest, &names(&["handbuck-core", "serde"])),
                vec![]
            );
            assert_eq!(
                check_shipped_dependencies(manifest, &names(&["handbuck-core", "ts-rs", "serde"])),
                vec![Violation {
                    file: manifest.to_string(),
                    line: 1,
                    rule: NO_BUILD_HOLDS_THE_TYPE_GENERATOR,
                    found: "ts-rs",
                }]
            );
        }
    }

    /// Protects layer rule 1: the file system planted in the core outside `files/` fails the
    /// check, and so does the network. Inside `files/` both are allowed.
    #[test]
    fn the_file_system_planted_outside_files_fails() {
        let planted = "pub fn read() -> String {\n    std::fs::read_to_string(\"a.md\").unwrap_or_default()\n}\n";
        assert_eq!(
            rules("crates/handbuck-core/src/document/mod.rs", planted),
            vec![CORE_REACHES_FILES_ONLY_THROUGH_FILES]
        );
        assert_eq!(
            rules(
                "crates/handbuck-core/src/project/watch.rs",
                "use std::net::TcpStream;\n"
            ),
            vec![CORE_REACHES_FILES_ONLY_THROUGH_FILES]
        );
        assert_eq!(
            rules("crates/handbuck-core/src/files/disk.rs", planted),
            Vec::<&str>::new()
        );
    }

    /// Protects layer rule 1 and trust gate 4 (finding 1 of the review of 0.1.0): the rule does
    /// not depend on how a path is spelled. Every ordinary way of reaching the file system, the
    /// network or another program from the core outside `files/` fails the check.
    #[test]
    fn every_spelling_of_the_file_system_and_the_network_fails() {
        for (planted, found) in [
            (
                "use std::{fs, io};\nfn read() { let _ = fs::read_to_string(\"a.md\"); }\n",
                "std::fs",
            ),
            (
                "use std::{io, net::TcpStream};\nfn call() { let _ = TcpStream::connect(\"example.com:80\"); }\n",
                "std::net",
            ),
            (
                "fn call() { let _ = std::process::Command::new(\"curl\"); }\n",
                "std::process",
            ),
            ("use std::{\n    io,\n    fs::File,\n};\n", "std::fs"),
            ("use ::std::fs;\n", "std::fs"),
            ("use std::fs as disk;\n", "std::fs"),
            ("use std::os::unix::net::UnixStream;\n", "std::net"),
            (
                "use std::{io::{self, Read}, path::Path, process};\n",
                "std::process",
            ),
            ("use tokio::{fs, io};\n", "tokio::fs"),
            (
                "fn call() { let _ = tokio::net::TcpStream::connect(\"example.com:80\"); }\n",
                "tokio::net",
            ),
            (
                "fn call() { let _ = tokio::process::Command::new(\"curl\"); }\n",
                "tokio::process",
            ),
            // With either of these two, `fs::read` needs no import that names `std::fs`.
            ("use std::*;\n", "std::*"),
            ("use std as standard;\n", "std as"),
            ("extern crate std as standard;\n", "std as"),
        ] {
            assert_eq!(
                check_file("crates/handbuck-core/src/document/mod.rs", planted)
                    .into_iter()
                    .map(|violation| (violation.rule, violation.found))
                    .collect::<Vec<_>>(),
                vec![(CORE_REACHES_FILES_ONLY_THROUGH_FILES, found)],
                "{planted}"
            );
            assert_eq!(
                rules("crates/handbuck-core/src/files/disk.rs", planted),
                Vec::<&str>::new(),
                "{planted}"
            );
        }
    }

    /// Protects layer rule 1 and trust gate 4 (finding 1 of the review of 0.1.0): the methods of
    /// a path that read the disk need no import, so they are named one by one.
    #[test]
    fn a_path_that_reads_the_disk_outside_files_fails() {
        let planted = "use std::path::Path;\nfn there(path: &Path) -> bool {\n    path.exists()\n}\nfn list(path: &Path) {\n    let _ = path.read_dir();\n}\n";
        assert_eq!(
            check_file("crates/handbuck-core/src/project/mod.rs", planted)
                .into_iter()
                .map(|violation| (violation.line, violation.found))
                .collect::<Vec<_>>(),
            vec![(3, "exists"), (6, "read_dir")]
        );
        for method in DISK_METHODS_OF_A_PATH {
            for planted in [
                format!("fn ask(path: &std::path::Path) {{ let _ = path.{method}(); }}\n"),
                format!(
                    "fn ask(path: &std::path::Path) {{ let _ = path\n        .{method} (); }}\n"
                ),
                format!(
                    "fn ask(paths: &[std::path::PathBuf]) {{ let _ = paths.iter().map(std::path::Path::{method}); }}\n"
                ),
            ] {
                assert_eq!(
                    rules("crates/handbuck-core/src/project/mod.rs", &planted),
                    vec![CORE_REACHES_FILES_ONLY_THROUGH_FILES],
                    "{planted}"
                );
                assert_eq!(
                    rules("crates/handbuck-core/src/files/disk.rs", &planted),
                    Vec::<&str>::new(),
                    "{planted}"
                );
            }
        }
        // A path that is only taken apart reads no disk.
        assert_eq!(
            rules(
                "crates/handbuck-core/src/project/mod.rs",
                "use std::path::{Path, PathBuf};\nfn name(path: &Path) -> Option<PathBuf> {\n    path.file_name().map(PathBuf::from)\n}\n"
            ),
            Vec::<&str>::new()
        );
    }

    /// Protects the rules from crying wolf: the rest of the standard library is the core's to
    /// use, in every spelling.
    #[test]
    fn the_rest_of_the_standard_library_passes() {
        for allowed in [
            "use std::{io::Read as _, fmt, collections::*};\n",
            "use std::io::prelude::*;\n",
            "use std::{\n    collections::{BTreeMap, BTreeSet},\n    io::{self, Write as _},\n};\n",
            "fn size() -> usize { std::mem::size_of::<std::path::PathBuf>() }\n",
            "fn pi() -> f64 { if true { std::f64::consts::PI } else { 0.0 } }\n",
            "mod process;\nmod fs;\nuse crate::fs::Files;\nfn net() {}\n",
        ] {
            assert_eq!(
                check_file("crates/handbuck-core/src/document/mod.rs", allowed),
                vec![],
                "{allowed}"
            );
        }
    }

    /// Protects layer rule 2: a Tauri import planted in the interface outside the bridge fails
    /// the check. Inside `src/bridge/` it is allowed.
    #[test]
    fn tauri_planted_in_the_interface_fails() {
        let planted = "import { invoke } from '@tauri-apps/api/core';\n";
        assert_eq!(
            rules("ui/src/shell/tree.ts", planted),
            vec![TAURI_ONLY_BEHIND_BRIDGE]
        );
        assert_eq!(
            rules("ui/src/shell/tree.tsx", planted),
            vec![TAURI_ONLY_BEHIND_BRIDGE]
        );
        assert_eq!(
            rules("ui/vite.config.ts", planted),
            vec![TAURI_ONLY_BEHIND_BRIDGE]
        );
        assert_eq!(
            rules(
                "ui/src/main.ts",
                "const tauri = window.__TAURI_INTERNALS__;\n"
            ),
            vec![TAURI_ONLY_BEHIND_BRIDGE]
        );
        assert_eq!(rules("ui/src/bridge/tauri.ts", planted), Vec::<&str>::new());
        // Finding 1 of the review of 0.1.0: an address in a string is not a comment, so what
        // follows it on the line is still read.
        assert_eq!(
            rules(
                "ui/src/shell/tree.ts",
                "const guide = 'https://example.com/guide'; const tauri = import('@tauri-apps/api/core');\n"
            ),
            vec![TAURI_ONLY_BEHIND_BRIDGE]
        );
    }

    /// Protects layer rule 3: HTML put on the page by the interface fails the check, in every
    /// form a framework offers. The one module that shows the core's HTML is allowed.
    #[test]
    fn html_planted_in_the_interface_fails() {
        for planted in [
            "element.innerHTML = text;\n",
            "element.insertAdjacentHTML('beforeend', text);\n",
            "<p>{@html text}</p>\n",
            "<p dangerouslySetInnerHTML={{ __html: text }} />\n",
            "new DOMParser().parseFromString(text, 'text/html');\n",
        ] {
            assert_eq!(
                rules("ui/src/rendered/view.ts", planted),
                vec![ONLY_THE_CORES_HTML],
                "{planted}"
            );
        }
        assert_eq!(
            rules(THE_ONE_HTML_SINK, "element.innerHTML = html;\n"),
            Vec::<&str>::new()
        );
        // Finding 1 of the review of 0.1.0: an address in a string is not a comment, so what
        // follows it on the line is still read.
        for planted in [
            "fetch('https://example.com/a').then((r) => r.text()).then((t) => { element.innerHTML = t; });\n",
            "fetch('//example.com/a').then((r) => r.text()).then((t) => { element.innerHTML = t; });\n",
            "const note = 'see // below'; element.innerHTML = note;\n",
            "const note = `a ${b} // c`; element.innerHTML = note;\n",
        ] {
            assert_eq!(
                rules("ui/src/rendered/view.ts", planted),
                vec![ONLY_THE_CORES_HTML],
                "{planted}"
            );
        }
    }

    /// Protects the rules from crying wolf: a comment may name what the code may not use, and
    /// files that are not source are not read as source.
    #[test]
    fn comments_and_other_files_pass() {
        assert_eq!(
            rules(
                "crates/handbuck-core/src/lib.rs",
                "//! No tauri:: and no std::fs here.\n"
            ),
            Vec::<&str>::new()
        );
        assert_eq!(
            rules(
                "crates/handbuck-core/src/project/mod.rs",
                "/// Never `std::fs`, never `path.exists()`: ask `files`.\nfn list<'a>(names: &'a [&'a str]) {} // not std::net either\n"
            ),
            Vec::<&str>::new()
        );
        assert_eq!(
            rules(
                "ui/src/main.ts",
                "// never use innerHTML or @tauri-apps here\nconst title = 'Handbuck'; // not innerHTML\n"
            ),
            Vec::<&str>::new()
        );
        assert_eq!(
            rules(
                "ui/package.json",
                "{ \"dependencies\": { \"@tauri-apps/api\": \"2\" } }\n"
            ),
            Vec::<&str>::new()
        );
        assert_eq!(
            rules(
                "app/src-tauri/src/main.rs",
                "use tauri::Manager;\nuse std::fs;\n"
            ),
            Vec::<&str>::new()
        );
    }
}
