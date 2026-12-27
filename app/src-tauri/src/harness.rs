//! How the app reports to the benchmark harness and to the tests that drive the built app.
//!
//! This file is part of the debug build only: it is compiled with the feature `harness`, which
//! `cargo xtask build` switches on and `cargo xtask build --release` does not. The release build
//! reads no variable of the harness and has no command for its report.
//!
//! In the debug build everything here is off unless the program is started with
//! `HANDBUCK_HARNESS_OUT` set, which only the harness does (`benchmarks/README.md`). Started
//! normally, the app reads that one variable, finds it unset, and nothing in this file runs
//! again: the page is told nothing and a report from it is dropped.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// What the harness asked for when it started the app.
struct Run {
    /// When the harness started the program, in milliseconds since 1970.
    started_at: f64,
    /// The file the report is appended to, as one line of JSON.
    out: PathBuf,
    /// Leave the program as soon as the report is written.
    exit: bool,
    /// What the page is asked to do before it reports, for example "contract".
    task: Option<String>,
    /// Moments the native side reached, in milliseconds since 1970. The first of a name counts.
    marks: Mutex<Vec<(&'static str, f64)>>,
}

#[derive(Clone)]
pub struct Harness(Option<Arc<Run>>);

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

impl Harness {
    pub fn from_environment() -> Self {
        let Some(out) = std::env::var_os("HANDBUCK_HARNESS_OUT") else {
            return Self(None);
        };
        let started_at = std::env::var("HANDBUCK_HARNESS_STARTED_AT")
            .ok()
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or_else(now);
        Self(Some(Arc::new(Run {
            started_at,
            out: PathBuf::from(out),
            exit: std::env::var("HANDBUCK_HARNESS_EXIT").as_deref() == Ok("1"),
            task: std::env::var("HANDBUCK_HARNESS_TASK")
                .ok()
                .filter(|task| !task.is_empty()),
            marks: Mutex::new(Vec::new()),
        })))
    }

    /// Notes that the native side reached a step.
    pub fn mark(&self, name: &'static str) {
        let Some(run) = &self.0 else { return };
        let at = now();
        if let Ok(mut marks) = run.marks.lock()
            && !marks.iter().any(|(existing, _)| *existing == name)
        {
            marks.push((name, at));
        }
    }

    /// The script that tells the page it is being measured. `None` when it is not.
    pub fn initialization_script(&self) -> Option<String> {
        let run = self.0.as_ref()?;
        let settings = serde_json::json!({ "task": run.task });
        Some(format!("window.__handbuckHarness = {settings};"))
    }
}

/// Called by the page when it has reached its last step. `marks` are moments on the page's
/// clock in milliseconds since 1970; they are reported, with the native ones, as milliseconds
/// since the harness started the program. `info` is reported as it is.
#[tauri::command]
pub fn harness_report(
    harness: tauri::State<'_, Harness>,
    marks: BTreeMap<String, f64>,
    info: serde_json::Value,
) {
    let Some(run) = &harness.0 else { return };
    let mut steps: BTreeMap<String, f64> = BTreeMap::new();
    let native = run
        .marks
        .lock()
        .map(|marks| marks.clone())
        .unwrap_or_default();
    for (name, at) in native
        .into_iter()
        .map(|(name, at)| (name.to_string(), at))
        .chain(marks)
    {
        steps
            .entry(name)
            .or_insert(((at - run.started_at) * 10.0).round() / 10.0);
    }
    let line = serde_json::json!({
        "version": handbuck_core::version(),
        "steps": steps,
        "info": info,
    });
    match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&run.out)
    {
        Ok(mut file) => {
            let _ = writeln!(file, "{line}");
            let _ = file.flush();
        }
        Err(error) => eprintln!("handbuck-app: cannot write {}: {error}", run.out.display()),
    }
    if run.exit {
        std::process::exit(0);
    }
}
