//! `cargo xtask build`: the desktop app and the browser version, into `dist/`.
//!
//! Building opens no window. Measuring does (`cargo xtask benchmark`).

use std::path::PathBuf;

use crate::tools::{Outcome, Steps, cargo, copy_folder, node, npm_tool, output, path, run};

pub const WASM_TARGET: &str = "wasm32-unknown-unknown";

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

/// Builds the core as WebAssembly and writes the files the interface imports. `profile` is
/// `dev` for the type check of `cargo xtask check` and `wasm-release` for a build that ships.
pub fn core_as_webassembly(profile: &str) -> Outcome {
    wasm_bindgen_matches_the_lock_file()?;
    run(
        "the core as WebAssembly",
        cargo().args([
            "build",
            "--package",
            "handbuck-wasm",
            "--target",
            WASM_TARGET,
            "--profile",
            profile,
        ]),
    )?;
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

/// Builds the interface for the desktop app (`app`) or for a browser (`web`).
pub fn interface(mode: &str) -> Outcome {
    run(
        "the interface",
        npm_tool("vite").current_dir(path(["ui"])).args([
            "build",
            "--mode",
            mode,
            "--logLevel",
            "warn",
        ]),
    )
}

/// Where Tauri leaves the app it built, and what it is called in `dist/`. Windows and Linux
/// are added in P07.
fn built_app() -> Option<(PathBuf, PathBuf)> {
    cfg!(target_os = "macos").then(|| {
        (
            path(["target", "release", "bundle", "macos", "Handbuck.app"]),
            path(["dist", "Handbuck.app"]),
        )
    })
}

/// `cargo xtask build`
pub fn build() -> Outcome {
    let mut steps = Steps::default();
    build_steps(&mut steps)?;
    steps.summary();
    println!("\nbuilt dist/web and the app in dist/");
    Ok(())
}

pub fn build_steps(steps: &mut Steps) -> Outcome {
    steps.step("the core as WebAssembly, for release", || {
        core_as_webassembly("wasm-release")
    })?;
    steps.step("the browser version, into dist/web", || {
        interface("web")?;
        copy_folder(&path(["ui", "dist-web"]), &path(["dist", "web"]))
    })?;
    steps.step("the interface for the desktop app", || interface("app"))?;
    steps.step("the desktop app, into dist/", || {
        let (from, to) = built_app().ok_or("the desktop app is built on macOS only until P07")?;
        run(
            "tauri build",
            npm_tool("tauri")
                .current_dir(path(["app", "src-tauri"]))
                .args(["build", "--bundles", "app"]),
        )?;
        copy_folder(&from, &to)?;
        // The program inside the bundle must stay runnable: copying keeps the mode on macOS.
        Ok(())
    })
}

/// `cargo xtask benchmark`: measures what `cargo xtask build` left in `dist/`. It opens the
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
