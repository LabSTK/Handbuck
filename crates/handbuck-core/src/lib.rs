//! The core of Handbuck.
//!
//! Everything that is true about a document lives here. The core has no window and no Tauri
//! type, and it reaches files only through `files`. The same source builds natively, for the
//! desktop app, and as WebAssembly, for the browser version.

pub mod bridge;
pub mod conformance;
pub mod document;
pub mod files;
pub mod history;
pub mod profile;
pub mod project;

/// The version of Handbuck. It is written once, in the workspace's `Cargo.toml`; the app and the
/// page show what this function returns.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    /// Protects the rule that the version is written in one place: the core reports the
    /// workspace's version, in the form `major.minor.patch`.
    #[test]
    fn version_is_the_workspace_version() {
        let version = super::version();
        let parts: Vec<&str> = version.split('.').collect();
        assert_eq!(parts.len(), 3, "{version}");
        assert!(
            parts.iter().all(|part| part.parse::<u32>().is_ok()),
            "{version}"
        );
        assert_eq!(version, env!("CARGO_PKG_VERSION"));
    }

    /// Protects the split between the two commands: this test is marked slow, so it runs in
    /// `cargo xtask slow-check` and never in `cargo xtask check`. It fails if it is run by the
    /// fast command, which does not set the variable.
    #[test]
    #[ignore = "slow"]
    fn a_slow_test_runs_only_in_the_slow_check() {
        assert_eq!(std::env::var("HANDBUCK_SLOW_CHECK").as_deref(), Ok("1"));
    }
}
