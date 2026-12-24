//! The message types of the `Bridge` are written once, in Rust. The TypeScript ones are
//! generated, and the check fails when the two are out of step.

use crate::tools::{Outcome, path};

fn generated_file() -> std::path::PathBuf {
    path(["ui", "src", "bridge", "messages.ts"])
}

/// `cargo xtask generate-types`
pub fn generate() -> Outcome {
    let file = generated_file();
    std::fs::write(&file, handbuck_core::bridge::typescript())
        .map_err(|error| format!("{}: {error}", file.display()))?;
    println!("wrote {}", file.display());
    Ok(())
}

/// Part of `cargo xtask check`.
pub fn check() -> Outcome {
    let file = generated_file();
    let on_disk = std::fs::read_to_string(&file).unwrap_or_default();
    compare(&on_disk, &handbuck_core::bridge::typescript())
}

fn compare(on_disk: &str, generated: &str) -> Outcome {
    if on_disk == generated {
        Ok(())
    } else {
        Err(String::from(
            "ui/src/bridge/messages.ts is out of step with crates/handbuck-core/src/bridge.rs.\n\
             Run `cargo xtask generate-types`.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::compare;

    /// Protects the check that the message types of the two sides agree: a TypeScript file that
    /// differs from what the Rust types give fails it.
    #[test]
    fn types_out_of_step_fail_the_check() {
        let generated = handbuck_core::bridge::typescript();
        assert!(compare(&generated, &generated).is_ok());
        assert!(compare(&generated.replace("about", "abuot"), &generated).is_err());
        assert!(compare("", &generated).is_err());
    }

    /// Protects the generated file: it declares every message type, each exported.
    #[test]
    fn every_message_type_is_generated() {
        let generated = handbuck_core::bridge::typescript();
        for name in ["Request", "Response", "ErrorCode"] {
            assert!(
                generated.contains(&format!("export type {name} =")),
                "{name} in:\n{generated}"
            );
        }
    }
}
