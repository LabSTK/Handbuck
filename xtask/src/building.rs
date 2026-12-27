//! `cargo xtask build`: the desktop app and the browser version, into `dist/`.
//!
//! There are two builds (the owner, 2026-12-27), in two folders so that one cannot be taken for
//! the other:
//!
//! ```text
//! dist/debug/     cargo xtask build            with the code that reports to the harness
//! dist/release/   cargo xtask build --release  without it; only when the owner asks
//! ```
//!
//! Building opens no window. Measuring does (`cargo xtask benchmark`).

use std::path::{Path, PathBuf};

use crate::tools::{Outcome, Steps, cargo, copy_folder, node, npm_tool, output, path, root, run};

pub const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// The two builds of the app and of the page (the owner, 2026-12-27). Both are optimised alike;
/// they differ only in the measuring code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    /// With the code that reports to the benchmark harness and to the tests that drive the
    /// built app and page. Every command builds this one.
    Debug,
    /// Without that code. Built only when it is asked for: `cargo xtask build --release`.
    Release,
}

impl Build {
    /// The folder of this build in `dist/`, and what the scripts of the harness call it
    /// (`HANDBUCK_BUILD`, `benchmarks/harness/places.mjs`).
    pub fn name(self) -> &'static str {
        match self {
            Build::Debug => "debug",
            Build::Release => "release",
        }
    }

    /// The mode the interface is built in for the desktop app (`app`) or a browser (`web`), and
    /// the folder in `ui/` that the bundler writes it to (`ui/vite.config.ts`).
    fn of_the_interface(self, target: &str) -> (String, String) {
        match self {
            Build::Debug => (target.to_string(), format!("dist-{target}")),
            Build::Release => (
                format!("{target}-release"),
                format!("dist-{target}-release"),
            ),
        }
    }

    /// What `tauri build` is given beyond the bundle to make. The debug build switches the
    /// measuring code of the shell on. The release build embeds the interface that was built
    /// without it.
    fn of_the_shell(self) -> Vec<String> {
        match self {
            Build::Debug => vec!["--features".into(), "harness".into()],
            Build::Release => {
                let (_, folder) = self.of_the_interface("app");
                vec![
                    "--config".into(),
                    format!(r#"{{"build":{{"frontendDist":"../../ui/{folder}"}}}}"#),
                ]
            }
        }
    }
}

/// The version of a crate in `Cargo.lock`.
fn locked_version(lock: &str, name: &str) -> Option<String> {
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == format!("name = \"{name}\"") {
            return lines
                .next()?
                .trim()
                .strip_prefix("version = \"")?
                .strip_suffix('"')
                .map(str::to_string);
        }
    }
    None
}

/// The tool that prepares the WebAssembly must be exactly the version of the crate in
/// `Cargo.lock`. This says so before the tool can fail in a less readable way.
fn wasm_bindgen_matches_the_lock_file() -> Outcome {
    let lock_file = path(["Cargo.lock"]);
    let lock = std::fs::read_to_string(&lock_file)
        .map_err(|error| format!("{}: {error}", lock_file.display()))?;
    let wanted =
        locked_version(&lock, "wasm-bindgen").ok_or("Cargo.lock does not name wasm-bindgen")?;
    let install =
        format!("Install it with: cargo install wasm-bindgen-cli --version {wanted} --locked");
    let printed = output(
        "wasm-bindgen --version",
        std::process::Command::new("wasm-bindgen").arg("--version"),
    )
    .map_err(|error| format!("{error}\nThe wasm-bindgen command-line tool is needed. {install}"))?;
    compare_wasm_bindgen(&printed, &wanted).map_err(|error| format!("{error} {install}"))
}

fn compare_wasm_bindgen(printed: &str, wanted: &str) -> Outcome {
    let found = printed.split_whitespace().nth(1).unwrap_or("");
    if found == wanted {
        Ok(())
    } else {
        Err(format!(
            "The wasm-bindgen tool is version {found:?}, and Cargo.lock needs {wanted}."
        ))
    }
}

/// The compiler's flags for a build that ships: those already set, and after them one for each
/// folder of the builder that must not be written into a program. The places of error messages
/// in dependencies would otherwise carry the home folder, and with it the name of the account.
fn replace_folders(
    already: &[String],
    home: Option<&Path>,
    cargo_home: &Path,
    repository: &Path,
) -> Vec<String> {
    let replace =
        |folder: &Path, with: &str| format!("--remap-path-prefix={}={with}", folder.display());
    let mut flags = already.to_vec();
    // Of several folders that match a path the compiler takes the last, so the widest is first.
    flags.extend(home.map(|home| replace(home, "/home")));
    flags.push(replace(cargo_home, "/cargo"));
    flags.push(replace(repository, "/handbuck"));
    flags
}

/// The separator of `CARGO_ENCODED_RUSTFLAGS`, which lets a flag hold a space, as a folder may.
const BETWEEN_FLAGS: char = '\u{1f}';

/// Sets the compiler's flags for a build that ships (`replace_folders`), on the command that
/// starts cargo, directly or through Tauri.
fn for_a_build_that_ships(command: &mut std::process::Command) -> &mut std::process::Command {
    let already: Vec<String> = match std::env::var("CARGO_ENCODED_RUSTFLAGS") {
        Ok(encoded) => encoded.split(BETWEEN_FLAGS).map(str::to_string).collect(),
        Err(_) => std::env::var("RUSTFLAGS")
            .map(|flags| flags.split_whitespace().map(str::to_string).collect())
            .unwrap_or_default(),
    };
    let home = std::env::home_dir();
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|home| home.join(".cargo")))
        .unwrap_or_else(|| PathBuf::from(".cargo"));
    let flags: Vec<String> = replace_folders(&already, home.as_deref(), &cargo_home, &root())
        .into_iter()
        .filter(|flag| !flag.is_empty())
        .collect();
    command.env(
        "CARGO_ENCODED_RUSTFLAGS",
        flags.join(&BETWEEN_FLAGS.to_string()),
    )
}

/// Builds the core as WebAssembly and writes the files the interface imports. `profile` is
/// `dev` for the type check of `cargo xtask check` and `wasm-release` for a build that ships.
pub fn core_as_webassembly(profile: &str) -> Outcome {
    wasm_bindgen_matches_the_lock_file()?;
    let mut build = cargo();
    build.args([
        "build",
        "--package",
        "handbuck-wasm",
        "--target",
        WASM_TARGET,
        "--profile",
        profile,
    ]);
    if profile != "dev" {
        for_a_build_that_ships(&mut build);
    }
    run("the core as WebAssembly", &mut build)?;
    let folder = if profile == "dev" { "debug" } else { profile };
    let built = path(["target", WASM_TARGET, folder, "handbuck_wasm.wasm"]);
    run(
        "wasm-bindgen",
        std::process::Command::new("wasm-bindgen")
            .args([
                "--target",
                "web",
                "--out-name",
                "handbuck_wasm",
                "--out-dir",
            ])
            .arg(path(["ui", "src", "bridge", "wasm"]))
            .arg(built),
    )
}

/// Builds the interface for the desktop app (`app`) or for a browser (`web`), and returns the
/// folder it was written to.
pub fn interface(target: &str, build: Build) -> Result<PathBuf, String> {
    let (mode, folder) = build.of_the_interface(target);
    run(
        "the interface",
        npm_tool("vite").current_dir(path(["ui"])).args([
            "build",
            "--mode",
            &mode,
            "--logLevel",
            "warn",
        ]),
    )?;
    Ok(path(["ui", &folder]))
}

/// Where Tauri leaves the app it built, and what it is called in the folder of a build.
/// Windows and Linux are added in P07.
fn built_app(build: Build) -> Option<(PathBuf, PathBuf)> {
    cfg!(target_os = "macos").then(|| {
        (
            path(["target", "release", "bundle", "macos", "Handbuck.app"]),
            path(["dist", build.name(), "Handbuck.app"]),
        )
    })
}

/// `cargo xtask build`, and with `--release` the release build.
pub fn build(build: Build) -> Outcome {
    let mut steps = Steps::default();
    build_steps(&mut steps, build)?;
    if build == Build::Release {
        steps.step(
            "the release build holds no measuring code, and its page starts",
            release_checks,
        )?;
    }
    steps.summary();
    println!(
        "\nbuilt the {name} build: dist/{name}/web and the app in dist/{name}/",
        name = build.name()
    );
    Ok(())
}

pub fn build_steps(steps: &mut Steps, build: Build) -> Outcome {
    let name = build.name();
    steps.step("the core as WebAssembly, for release", || {
        core_as_webassembly("wasm-release")
    })?;
    steps.step(
        &format!("the browser version, into dist/{name}/web"),
        || copy_folder(&interface("web", build)?, &path(["dist", name, "web"])),
    )?;
    steps.step("the interface for the desktop app", || {
        interface("app", build).map(|_| ())
    })?;
    steps.step(&format!("the desktop app, into dist/{name}/"), || {
        let (from, to) =
            built_app(build).ok_or("the desktop app is built on macOS only until P07")?;
        run(
            "tauri build",
            for_a_build_that_ships(
                npm_tool("tauri")
                    .current_dir(path(["app", "src-tauri"]))
                    .args(["build", "--bundles", "app"])
                    .args(build.of_the_shell()),
            ),
        )?;
        // The program inside the bundle must stay runnable: copying keeps the mode on macOS.
        copy_folder(&from, &to)
    })
}

/// What `cargo xtask build --release` ends with. The release build cannot report, so the
/// contract, the policy probe and the benchmarks never run on it: it is checked by what it does
/// not hold and by a start of its page. No window is opened.
fn release_checks() -> Outcome {
    let tests = [
        path(["tests", "release", "holds-no-measuring-code.test.mjs"]),
        path(["tests", "built", "starts-normally.test.mjs"]),
        path(["tests", "built", "core-cannot-be-reached.test.mjs"]),
        path(["tests", "built", "names-no-folder-of-the-builder.test.mjs"]),
    ];
    let mut command = node();
    command.arg("--test").args(tests);
    command.env("HANDBUCK_BUILD", Build::Release.name());
    run("the tests of the release build", &mut command)
}

/// `cargo xtask benchmark`: measures what `cargo xtask build` left in `dist/debug/`. It opens the
/// app's window and a Chrome window. The options are the benchmark's own
/// (`benchmarks/harness/options.mjs`): with `--record` the numbers are kept for this machine.
pub fn benchmark(options: &[&str]) -> Outcome {
    let mut command = node();
    command.arg(path(["benchmarks", "run.mjs"]));
    command.args(options);
    run("the benchmarks", &mut command)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Protects the rule about private data (finding 5 of the review of 0.1.0): the compiler is
    /// told to write stand-ins for the builder's folders into a program. The widest folder comes
    /// first, because of several that match the compiler takes the last.
    #[test]
    fn the_folders_of_the_builder_are_replaced_in_a_build() {
        let home = Path::new("/Users/someone");
        let flags = replace_folders(
            &[],
            Some(home),
            &home.join(".cargo"),
            &home.join("Code").join("Handbuck"),
        );
        assert_eq!(
            flags,
            [
                "--remap-path-prefix=/Users/someone=/home",
                "--remap-path-prefix=/Users/someone/.cargo=/cargo",
                "--remap-path-prefix=/Users/someone/Code/Handbuck=/handbuck",
            ]
        );
        // Flags that were set already are kept, and a machine without a home folder is no error.
        let flags = replace_folders(
            &["-Ctarget-cpu=native".to_string()],
            None,
            Path::new("/opt/cargo"),
            Path::new("/work/handbuck"),
        );
        assert_eq!(
            flags,
            [
                "-Ctarget-cpu=native",
                "--remap-path-prefix=/opt/cargo=/cargo",
                "--remap-path-prefix=/work/handbuck=/handbuck",
            ]
        );
    }

    /// Protects the build from the pitfall named in P00: the tool that prepares the WebAssembly
    /// must match the version in `Cargo.lock` exactly.
    #[test]
    fn another_version_of_wasm_bindgen_is_refused() {
        let lock = "[[package]]\nname = \"wasm-bindgen\"\nversion = \"0.2.130\"\n\n[[package]]\nname = \"wasm-bindgen-macro\"\nversion = \"0.2.131\"\n";
        assert_eq!(
            locked_version(lock, "wasm-bindgen").as_deref(),
            Some("0.2.130")
        );
        assert_eq!(locked_version(lock, "absent"), None);
        assert!(compare_wasm_bindgen("wasm-bindgen 0.2.130\n", "0.2.130").is_ok());
        assert!(compare_wasm_bindgen("wasm-bindgen 0.2.131\n", "0.2.130").is_err());
        assert!(compare_wasm_bindgen("", "0.2.130").is_err());
    }
}
