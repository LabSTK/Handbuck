//! `cargo xtask check` and `cargo xtask slow-check`.
//!
//! `check` is run after every change. `slow-check` is everything in `check` and then what takes
//! long or opens windows: it builds the app and the page, drives both, and measures them.
//! A test is slow by a marker, not by its name: in Rust `#[ignore = "slow"]`.

use crate::building::{benchmark, build_steps, core_as_webassembly, interface};
use crate::tools::{Outcome, Steps, cargo, node, npm_tool, path, run};
use crate::{layers, licences, types};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Speed {
    Fast,
    Slow,
}

/// What follows `cargo test`: the slow command also runs the tests marked slow.
fn test_arguments(speed: Speed) -> Vec<&'static str> {
    let mut arguments = vec!["test", "--workspace", "--locked"];
    if speed == Speed::Slow {
        arguments.extend(["--", "--include-ignored"]);
    }
    arguments
}

/// `cargo xtask check`
pub fn check() -> Outcome {
    let mut steps = Steps::default();
    check_steps(&mut steps, Speed::Fast)?;
    steps.summary();
    println!("\ncheck passed");
    Ok(())
}

/// `cargo xtask slow-check`
pub fn slow_check() -> Outcome {
    println!("slow-check opens windows on the screen: the app, and Chrome.");
    let mut steps = Steps::default();
    check_steps(&mut steps, Speed::Slow)?;
    build_steps(&mut steps)?;
    steps.step("the built app and the built page, driven", || {
        let tests = crate::tools::files_under(&path(["tests", "built"]), &[]);
        let mut command = node();
        command.arg("--test");
        command.args(
            tests
                .iter()
                .filter(|(name, _)| name.ends_with(".test.mjs"))
                .map(|(_, file)| file),
        );
        run("the tests of the built app and page", &mut command)
    })?;
    steps.step(
        "the benchmarks, against the budgets and the last record",
        || benchmark(false),
    )?;
    steps.summary();
    println!("\nslow-check passed");
    Ok(())
}

fn check_steps(steps: &mut Steps, speed: Speed) -> Outcome {
    steps.step("the message types of the two sides agree", types::check)?;
    steps.step("the layer rules", layers::check)?;
    steps.step("licences and NOTICE", licences::check)?;
    steps.step("Rust formatting", || {
        run("cargo fmt", cargo().args(["fmt", "--all", "--check"]))
    })?;
    steps.step("TypeScript formatting and lints", || {
        run("biome", npm_tool("biome").args(["ci", "."]))
    })?;
    // The interface imports the files wasm-bindgen writes, so its types need them.
    steps.step("the core compiles to WebAssembly", || {
        core_as_webassembly("dev")
    })?;
    steps.step("TypeScript types", || {
        run(
            "tsc",
            npm_tool("tsc").current_dir(path(["ui"])).args(["--noEmit"]),
        )
    })?;
    steps.step("the tests of the interface", || {
        run(
            "vitest",
            npm_tool("vitest").current_dir(path(["ui"])).args(["run"]),
        )
    })?;
    steps.step("the harness's own tests", || {
        let tests = crate::tools::files_under(&path(["benchmarks"]), &["records"])
            .into_iter()
            .chain(crate::tools::files_under(
                &path(["conformance"]),
                &["cases"],
            ))
            .chain(crate::tools::files_under(
                &path(["corpus"]),
                &["generated", "fetched"],
            ));
        let mut command = node();
        command.arg("--test");
        command.args(
            tests
                .filter(|(name, _)| name.ends_with(".test.mjs"))
                .map(|(_, file)| file),
        );
        run("node --test", &mut command)
    })?;
    // The shell embeds the interface when it is compiled, so the folder has to exist.
    if !path(["ui", "dist-app", "index.html"]).exists() {
        steps.step(
            "the interface for the desktop app, which the shell embeds",
            || interface("app"),
        )?;
    }
    steps.step("Rust lints", || {
        run(
            "cargo clippy",
            cargo().args([
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "--deny",
                "warnings",
            ]),
        )
    })?;
    steps.step("Rust tests, with conformance on the native core", || {
        let mut command = cargo();
        command.args(test_arguments(speed));
        if speed == Speed::Slow {
            command.env("HANDBUCK_SLOW_CHECK", "1");
        }
        run("cargo test", &mut command)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Protects the split between the two commands: tests marked slow are asked for by
    /// `slow-check` and never by `check`.
    #[test]
    fn only_the_slow_check_runs_tests_marked_slow() {
        assert!(!test_arguments(Speed::Fast).contains(&"--include-ignored"));
        assert!(test_arguments(Speed::Slow).contains(&"--include-ignored"));
    }
}
