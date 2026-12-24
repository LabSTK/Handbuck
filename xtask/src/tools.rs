//! Running the tools the commands are made of, and finding the repository.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

pub type Outcome = Result<(), String>;

/// The top of the repository: the folder above this crate.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// A path inside the repository, from its parts.
pub fn path<const N: usize>(parts: [&str; N]) -> PathBuf {
    parts.iter().fold(root(), |path, part| path.join(part))
}

pub fn cargo() -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(root());
    command
}

pub fn node() -> Command {
    let mut command = Command::new("node");
    command.current_dir(root());
    command
}

/// A tool installed by npm, such as `vite` or `biome`. On Windows npm installs a `.cmd` file.
pub fn npm_tool(name: &str) -> Command {
    let file = if cfg!(windows) {
        format!("{name}.cmd")
    } else {
        name.to_string()
    };
    let mut command = Command::new(path(["node_modules", ".bin"]).join(file));
    command.current_dir(root());
    command
}

/// Runs a tool and waits for it. Its output goes straight to the terminal.
pub fn run(what: &str, command: &mut Command) -> Outcome {
    let status = command.status().map_err(|error| {
        format!(
            "{what}: could not start {:?}: {error}",
            command.get_program()
        )
    })?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what}: failed ({status})"))
    }
}

/// Runs a tool and returns what it printed.
pub fn output(what: &str, command: &mut Command) -> Result<String, String> {
    let output = command.output().map_err(|error| {
        format!(
            "{what}: could not start {:?}: {error}",
            command.get_program()
        )
    })?;
    if !output.status.success() {
        return Err(format!(
            "{what}: failed ({})\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The steps of a command, run in order until one fails, with a summary at the end.
#[derive(Default)]
pub struct Steps {
    done: Vec<(String, f64)>,
}

impl Steps {
    pub fn step(&mut self, name: &str, work: impl FnOnce() -> Outcome) -> Outcome {
        println!("\n── {name}");
        let started = Instant::now();
        let result = work();
        let seconds = started.elapsed().as_secs_f64();
        match result {
            Ok(()) => {
                self.done.push((name.to_string(), seconds));
                Ok(())
            }
            Err(message) => {
                self.summary();
                Err(format!("FAILED  {name}\n{message}"))
            }
        }
    }

    pub fn summary(&self) {
        println!();
        for (name, seconds) in &self.done {
            println!("ok  {seconds:>6.1} s  {name}");
        }
    }
}

/// Every file under a folder, as paths relative to the repository with `/` between the parts.
/// Folders whose name is in `skip` are not entered.
pub fn files_under(folder: &Path, skip: &[&str]) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut waiting = vec![folder.to_path_buf()];
    let root = root();
    while let Some(next) = waiting.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !skip.contains(&name.as_str()) {
                    waiting.push(path);
                }
            } else if kind.is_file() {
                let relative = path.strip_prefix(&root).unwrap_or(&path);
                let parts: Vec<String> = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect();
                found.push((parts.join("/"), path));
            }
        }
    }
    found.sort();
    found
}

/// Copies a folder and everything in it, replacing what was at the destination.
pub fn copy_folder(from: &Path, to: &Path) -> Outcome {
    let describe = |error: std::io::Error, path: &Path| format!("{}: {error}", path.display());
    if to.exists() {
        std::fs::remove_dir_all(to).map_err(|error| describe(error, to))?;
    }
    let mut waiting = vec![(from.to_path_buf(), to.to_path_buf())];
    while let Some((source, destination)) = waiting.pop() {
        std::fs::create_dir_all(&destination).map_err(|error| describe(error, &destination))?;
        for entry in std::fs::read_dir(&source).map_err(|error| describe(error, &source))? {
            let entry = entry.map_err(|error| describe(error, &source))?;
            let kind = entry
                .file_type()
                .map_err(|error| describe(error, &entry.path()))?;
            let target = destination.join(entry.file_name());
            if kind.is_dir() {
                waiting.push((entry.path(), target));
            } else if kind.is_file() {
                std::fs::copy(entry.path(), &target).map_err(|error| describe(error, &target))?;
            }
        }
    }
    Ok(())
}
