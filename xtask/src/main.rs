//! The commands of the Handbuck repository.
//!
//! ```text
//! cargo xtask check           after every change
//! cargo xtask slow-check      before a phase or a fix is called done; it opens windows
//! cargo xtask build           the debug build of the desktop app and the browser version, into
//!                             dist/debug/; with --release the release build, without the
//!                             measuring code, into dist/release/
//! cargo xtask generate-types  writes the TypeScript message types from the Rust ones
//! cargo xtask notice          writes NOTICE from the lock files
//! cargo xtask benchmark       measures the built app and page; --record keeps the numbers,
//!                             and --accept <measure> with it keeps a worse one the owner accepted
//! ```
//!
//! They are the same on macOS, Windows and Linux: no shell script, and no path built by joining
//! strings.

mod building;
mod checks;
mod dependencies;
mod layers;
mod licences;
mod tools;
mod types;

use std::process::ExitCode;

use building::Build;

const USAGE: &str = "usage: cargo xtask <check | slow-check | build [--release] | generate-types | notice | benchmark [--record [--accept <measure>]…]>";

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Asked<'a> {
    Check,
    SlowCheck,
    Build(Build),
    GenerateTypes,
    Notice,
    /// The benchmark reads its own options, before it opens a window.
    Benchmark(&'a [&'a str]),
}

/// Reads the command line. Every build is the debug build except the one that is asked for with
/// `build --release`.
fn read<'a>(arguments: &'a [&'a str]) -> Result<Asked<'a>, String> {
    match arguments {
        ["check"] => Ok(Asked::Check),
        ["slow-check"] => Ok(Asked::SlowCheck),
        ["build"] => Ok(Asked::Build(Build::Debug)),
        ["build", "--release"] => Ok(Asked::Build(Build::Release)),
        ["generate-types"] => Ok(Asked::GenerateTypes),
        ["notice"] => Ok(Asked::Notice),
        ["benchmark", options @ ..] => Ok(Asked::Benchmark(options)),
        _ => Err(USAGE.to_string()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = read(&arguments).and_then(|asked| match asked {
        Asked::Check => checks::check(),
        Asked::SlowCheck => checks::slow_check(),
        Asked::Build(build) => building::build(build),
        Asked::GenerateTypes => types::generate(),
        Asked::Notice => licences::write_notice(),
        Asked::Benchmark(options) => building::benchmark(options),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("\n{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Protects the owner's decision of 2026-12-27 (item 11 of the review of 0.1.0): only the
    /// flag `--release` of `build` asks for the release build. No other command takes it, and
    /// `build` without it is the debug build.
    #[test]
    fn only_the_flag_asks_for_the_release_build() {
        assert_eq!(read(&["build"]), Ok(Asked::Build(Build::Debug)));
        assert_eq!(
            read(&["build", "--release"]),
            Ok(Asked::Build(Build::Release))
        );
        for refused in [
            &["build", "--debug"][..],
            &["build", "release"],
            &["build", "--release", "--release"],
            &["check", "--release"],
            &["slow-check", "--release"],
            &["notice", "--release"],
            &["generate-types", "--release"],
        ] {
            assert_eq!(read(refused), Err(USAGE.to_string()), "{refused:?}");
        }
    }

    /// Protects the commands: each is read as itself, and anything else is answered with the
    /// usage.
    #[test]
    fn the_commands_are_read() {
        assert_eq!(read(&["check"]), Ok(Asked::Check));
        assert_eq!(read(&["slow-check"]), Ok(Asked::SlowCheck));
        assert_eq!(read(&["generate-types"]), Ok(Asked::GenerateTypes));
        assert_eq!(read(&["notice"]), Ok(Asked::Notice));
        assert_eq!(read(&["benchmark"]), Ok(Asked::Benchmark(&[])));
        assert_eq!(
            read(&["benchmark", "--record", "--accept", "app.shell"]),
            Ok(Asked::Benchmark(&["--record", "--accept", "app.shell"]))
        );
        assert_eq!(read(&[]), Err(USAGE.to_string()));
        assert_eq!(read(&["chekc"]), Err(USAGE.to_string()));
    }
}
