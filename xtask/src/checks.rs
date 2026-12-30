//! `cargo xtask check` and `cargo xtask slow-check`.
//!
//! `check` is run after every change. `slow-check` is everything in `check` and then what takes
//! long or opens windows: it builds the app and the page, drives both, and measures them.
//! A test is slow by a marker, not by its name: in Rust `#[ignore = "slow"]`.

use crate::building::{
    Build, benchmark, build_steps, core_as_webassembly, interface, the_core_checks_its_arithmetic,
};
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

/// The variable the fuzz runs of the core read their seed from.
const FUZZ_SEED: &str = "HANDBUCK_FUZZ_SEED";

/// The seed of the fuzz runs. It is the one the command was given, so that a run can be
/// repeated; without one it is taken from the clock, so that every slow check tries texts no
/// check tried before. The tests themselves read no clock: the seed is handed to them.
fn fuzz_seed(given: Option<&str>, clock: u128) -> Result<u64, String> {
    match given {
        Some(given) => given
            .parse()
            .map_err(|_| format!("{FUZZ_SEED} is {given:?}, which is no whole number")),
        // Nine digits: enough for a new one each time, and short enough to type again.
        None => u64::try_from(clock % 1_000_000_000).map_err(|error| error.to_string()),
    }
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
    // The debug build: only it can report to the tests and to the benchmarks.
    build_steps(&mut steps, Build::Debug)?;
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
        "the benchmarks, against the budgets and the lowest record",
        || benchmark(&[]),
    )?;
    steps.summary();
    println!("\nslow-check passed");
    Ok(())
}

fn check_steps(steps: &mut Steps, speed: Speed) -> Outcome {
    steps.step("the message types of the two sides agree", types::check)?;
    steps.step("the layer rules", layers::check)?;
    steps.step("licences and NOTICE", licences::check)?;
    steps.step(
        "the builds that ship check the core's arithmetic",
        the_core_checks_its_arithmetic,
    )?;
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
            || interface("app", Build::Debug).map(|_| ()),
        )?;
    }
    // The shell is two programs: with its measuring code (the debug build) and without (the
    // release build, which nothing else builds). Both are held to the lints, so that neither
    // stops compiling unnoticed.
    steps.step("Rust lints, with the shell of both builds", || {
        let lints = |what: &str, which: &[&str]| {
            run(
                what,
                cargo().arg("clippy").args(which).args([
                    "--all-targets",
                    "--locked",
                    "--",
                    "--deny",
                    "warnings",
                ]),
            )
        };
        lints("cargo clippy", &["--workspace", "--all-features"])?;
        lints(
            "cargo clippy, the shell of the release build",
            &["--package", "handbuck-app"],
        )
    })?;
    if speed == Speed::Slow {
        // The slow tests of the core run over the whole corpus, which is made and not stored.
        steps.step("the corpus is generated", || {
            run(
                "node corpus/generate.mjs",
                node().arg(path(["corpus", "generate.mjs"])),
            )
        })?;
    }
    steps.step("Rust tests, with conformance on the native core", || {
        let mut command = cargo();
        command.args(test_arguments(speed));
        if speed == Speed::Slow {
            let given = std::env::var(FUZZ_SEED).ok();
            let clock = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_nanos());
            let seed = fuzz_seed(given.as_deref(), clock)?;
            println!(
                "the fuzz runs have the seed {seed}: {FUZZ_SEED}={seed} cargo xtask slow-check repeats them"
            );
            command.env("HANDBUCK_SLOW_CHECK", "1");
            command.env(FUZZ_SEED, seed.to_string());
        }
        run("cargo test", &mut command)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Protects the fuzz runs (the small things of the review of 0.1.2): a slow check hands
    /// them a new seed each time, and the seed it was given when a run is to be repeated. A
    /// seed that is no whole number is an error, not a run with another seed.
    #[test]
    fn the_fuzz_seed_is_the_given_one_or_a_new_one() {
        assert_eq!(fuzz_seed(Some("42"), 7), Ok(42));
        assert_eq!(fuzz_seed(None, 1_234_567_890_123), Ok(567_890_123));
        assert_ne!(fuzz_seed(None, 1), fuzz_seed(None, 2));
        assert!(fuzz_seed(Some("forty-two"), 7).is_err());
        assert!(fuzz_seed(Some("-1"), 7).is_err());
        assert!(fuzz_seed(Some(""), 7).is_err());
    }

    /// Protects the split between the two commands: tests marked slow are asked for by
    /// `slow-check` and never by `check`.
    #[test]
    fn only_the_slow_check_runs_tests_marked_slow() {
        assert!(!test_arguments(Speed::Fast).contains(&"--include-ignored"));
        assert!(test_arguments(Speed::Slow).contains(&"--include-ignored"));
    }
}
