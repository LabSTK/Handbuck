//! What a package is linked from, as `cargo tree` resolves it for that package alone.
//!
//! `cargo metadata` resolves the workspace as one: a feature that the xtask switches on in the
//! core then shows in every package, and the app and the page seem to contain what only the
//! xtask uses. `cargo tree --package` resolves one package, which is what a build of it does.

use std::collections::{BTreeMap, BTreeSet};

use crate::tools::{cargo, output};

/// One crate in the tree of a package.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Crate {
    pub name: String,
    pub version: String,
    pub licence: Option<String>,
    /// A macro runs while its user is compiled. It is part of no program.
    pub is_macro: bool,
}

/// What `cargo tree` is asked to print for each crate: the crate, a tab, its licence.
const FORMAT: &str = "{p}\t{l}";

/// Reads what `cargo tree --prefix depth` printed with [`FORMAT`]: every crate with how deep it
/// stands under the package that was asked for. A line that ends in `(*)` is a crate that was
/// printed before; its own dependencies stand under its first line only.
fn read(text: &str) -> Vec<(usize, Crate)> {
    text.lines()
        .filter_map(|line| {
            let digits = line.chars().take_while(char::is_ascii_digit).count();
            let depth = line[..digits].parse().ok()?;
            let line = line[digits..].trim_end().trim_end_matches(" (*)");
            let (described, licence) = line.split_once('\t').unwrap_or((line, ""));
            let mut words = described.split_whitespace();
            let name = words.next()?.to_string();
            let version = words.next()?.trim_start_matches('v').to_string();
            Some((
                depth,
                Crate {
                    name,
                    version,
                    licence: (!licence.trim().is_empty()).then(|| licence.trim().to_string()),
                    is_macro: described.contains("(proc-macro)"),
                },
            ))
        })
        .collect()
}

/// The crates a program is linked from: the package asked for and everything it depends on,
/// followed through, without the macros and without what only a macro needs.
fn linked(tree: &[(usize, Crate)]) -> Vec<Crate> {
    let key = |one: &Crate| (one.name.clone(), one.version.clone());
    let mut crates: BTreeMap<(String, String), &Crate> = BTreeMap::new();
    let mut needs: BTreeMap<(String, String), Vec<(String, String)>> = BTreeMap::new();
    // The crate last seen at each depth: the one a deeper line stands under.
    let mut above: Vec<(String, String)> = Vec::new();
    for (depth, one) in tree {
        crates.entry(key(one)).or_insert(one);
        above.truncate(*depth);
        if let Some(user) = above.last() {
            needs.entry(user.clone()).or_default().push(key(one));
        }
        above.push(key(one));
    }

    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    let mut waiting: Vec<(String, String)> = tree
        .iter()
        .filter(|(depth, _)| *depth == 0)
        .map(|(_, one)| key(one))
        .collect();
    while let Some(next) = waiting.pop() {
        if crates.get(&next).is_none_or(|one| one.is_macro) || !seen.insert(next.clone()) {
            continue;
        }
        waiting.extend(needs.get(&next).into_iter().flatten().cloned());
    }
    seen.iter()
        .filter_map(|key| crates.get(key))
        .map(|one| (*one).clone())
        .collect()
}

/// The crates a package of this workspace is linked from. `target` is a target triple, or `all`
/// for every system; without one it is the system this runs on.
pub fn linked_into(package: &str, target: Option<&str>) -> Result<Vec<Crate>, String> {
    let mut command = cargo();
    command.args([
        "tree",
        "--locked",
        "--package",
        package,
        "--edges",
        "normal",
        "--prefix",
        "depth",
        "--format",
        FORMAT,
    ]);
    if let Some(target) = target {
        command.args(["--target", target]);
    }
    Ok(linked(&read(&output("cargo tree", &mut command)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree as `cargo tree` prints it: `shared` is first seen under a macro, and again, with
    /// its dependency left out, under a crate that is linked.
    const TREE: &str = "0page v0.1.0 (/somewhere/page)\tApache-2.0\n\
        1data v1.0.2\tMIT OR Apache-2.0\n\
        2derive v1.0.2 (proc-macro)\tMIT OR Apache-2.0\n\
        3parser v3.0.1\tMIT OR Apache-2.0\n\
        4ident v1.0.0\t(MIT OR Apache-2.0) AND Unicode-3.0\n\
        3shared v0.2.0\tMIT\n\
        4tables v0.4.0\t\n\
        1glue v0.2.0\tMIT OR Apache-2.0\n\
        2derive v1.0.2 (proc-macro)\tMIT OR Apache-2.0 (*)\n\
        2shared v0.2.0\tMIT (*)\n";

    fn names(crates: &[Crate]) -> Vec<&str> {
        crates.iter().map(|one| one.name.as_str()).collect()
    }

    /// Protects `NOTICE` and layer rule 4: a line of `cargo tree` is read into the crate, its
    /// version, its licence and whether it is a macro.
    #[test]
    fn a_tree_is_read_line_by_line() {
        let tree = read(TREE);
        assert_eq!(tree.len(), 10);
        assert_eq!(
            tree[2],
            (
                2,
                Crate {
                    name: "derive".into(),
                    version: "1.0.2".into(),
                    licence: Some("MIT OR Apache-2.0".into()),
                    is_macro: true,
                }
            )
        );
        assert_eq!(
            tree[4].1.licence.as_deref(),
            Some("(MIT OR Apache-2.0) AND Unicode-3.0")
        );
        assert_eq!(tree[6].1.licence, None);
        assert_eq!(
            (tree[9].0, tree[9].1.name.as_str(), tree[9].1.is_macro),
            (2, "shared", false)
        );
    }

    /// Protects `NOTICE` (finding 6 of the review of 0.1.0): a build contains neither a macro
    /// nor what only a macro needs, and it does contain what a linked crate needs even where
    /// `cargo tree` printed that only under a macro.
    #[test]
    fn a_program_is_linked_from_everything_but_macros() {
        assert_eq!(
            names(&linked(&read(TREE))),
            ["data", "glue", "page", "shared", "tables"]
        );
    }
}
