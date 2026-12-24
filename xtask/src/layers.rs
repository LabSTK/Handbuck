//! The layer rules of the repository, as checks that fail.
//!
//! 1. The core does not depend on Tauri, and names the file system or the network only in
//!    `files/`.
//! 2. Nothing in `ui/` outside `src/bridge/` imports Tauri.
//! 3. The interface puts no HTML on the page itself. Only `ui/src/rendered/core-html.ts` may,
//!    and it is given HTML made by the core's renderer.
//!
//! 4. The desktop app links no network client: nothing in it can open a connection.
//!
//! The rules read the source as text. That is blunt on purpose: a rule that a comment can trip
//! is cheaper than a rule that a clever import can pass.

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
    "the core names the file system and the network only in files/";
const TAURI_ONLY_BEHIND_BRIDGE: &str = "only ui/src/bridge/ imports Tauri";
const ONLY_THE_CORES_HTML: &str = "only ui/src/rendered/core-html.ts puts HTML on the page";

const APP_HAS_NO_NETWORK_CLIENT: &str = "the desktop app links no network client";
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

const CORE_SOURCE: &str = "crates/handbuck-core/src/";
const CORE_FILES: &str = "crates/handbuck-core/src/files/";
const UI: &str = "ui/";
const UI_SOURCE: &str = "ui/src/";
const UI_BRIDGE: &str = "ui/src/bridge/";
const THE_ONE_HTML_SINK: &str = "ui/src/rendered/core-html.ts";

const TAURI_IN_RUST: [&str; 4] = ["tauri::", "tauri_", "wry::", "tao::"];
const FILES_AND_NETWORK_IN_RUST: [&str; 4] = ["std::fs", "std::net", "tokio::fs", "tokio::net"];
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
const INTERFACE_SOURCE: [&str; 7] = [".ts", ".tsx", ".js", ".mjs", ".svelte", ".html", ".css"];

/// The violations in one file. `file` is relative to the repository, with `/` between its parts.
pub fn check_file(file: &str, text: &str) -> Vec<Violation> {
    let mut forbidden: Vec<(&'static str, &[&'static str])> = Vec::new();
    if file.starts_with(CORE_SOURCE) && file.ends_with(".rs") {
        forbidden.push((CORE_HAS_NO_TAURI, &TAURI_IN_RUST));
        if !file.starts_with(CORE_FILES) {
            forbidden.push((
                CORE_REACHES_FILES_ONLY_THROUGH_FILES,
                &FILES_AND_NETWORK_IN_RUST,
            ));
        }
    } else if file.starts_with(UI) && INTERFACE_SOURCE.iter().any(|ending| file.ends_with(ending)) {
        if !file.starts_with(UI_BRIDGE) {
            forbidden.push((TAURI_ONLY_BEHIND_BRIDGE, &TAURI_IN_THE_INTERFACE));
        }
        if file.starts_with(UI_SOURCE) && file != THE_ONE_HTML_SINK {
            forbidden.push((ONLY_THE_CORES_HTML, &HTML_SINKS));
        }
    }

    let mut violations = Vec::new();
    for (index, line) in text.lines().enumerate() {
        // What follows `//` is a comment, which may name what the code may not use.
        let code = line.split("//").next().unwrap_or("");
        for (rule, words) in &forbidden {
            if let Some(found) = words.iter().find(|word| code.contains(**word)) {
                violations.push(Violation {
                    file: file.to_string(),
                    line: index + 1,
                    rule,
                    found,
                });
            }
        }
    }
    violations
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

/// Part of `cargo xtask check`.
pub fn check() -> Outcome {
    let mut violations = Vec::new();
    for (file, on_disk) in files_under(&path(["crates", "handbuck-core", "src"]), &[])
        .into_iter()
        .chain(files_under(
            &path(["ui"]),
            &["node_modules", "dist-app", "dist-web", "wasm"],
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
    violations.extend(check_app_dependencies(&dependencies(
        "handbuck-app",
        "normal",
    )?));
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
            rules("ui/src/shell/Tree.svelte", planted),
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
                "ui/src/main.ts",
                "// never use innerHTML or @tauri-apps here\n"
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
