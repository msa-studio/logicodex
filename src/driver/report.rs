//! What a command reports besides errors: the output options, and the time of each step for `--timings`. Add a new step here and start it in the driver.
use std::time::{Duration, Instant};

use super::{CompilationTarget, DiagnosticLanguage, Profile};

/// How `compile` and `check` report to the user.
#[derive(Debug, Clone, Copy)]
pub struct Output {
    pub language: DiagnosticLanguage,
    /// No status lines. Errors and warnings stay.
    pub quiet: bool,
    /// Print the time of each step after the work.
    pub timings: bool,
}

impl From<DiagnosticLanguage> for Output {
    fn from(language: DiagnosticLanguage) -> Self {
        Self {
            language,
            quiet: false,
            timings: false,
        }
    }
}

/// The steps of one command. Without `--timings` it never reads the clock.
pub(super) struct Steps {
    start: Option<Instant>,
    running: Option<(&'static str, Instant)>,
    done: Vec<(&'static str, Duration)>,
    /// Whether the passes ran; unknown until the object is written.
    optimized: Option<bool>,
}

impl Steps {
    pub(super) fn new(timings: bool) -> Self {
        Self {
            start: timings.then(Instant::now),
            running: None,
            done: Vec::new(),
            optimized: None,
        }
    }

    pub(super) fn timed(&self) -> bool {
        self.start.is_some()
    }

    /// End the running step and start the step whose name has the catalog key `step`.
    pub(super) fn start(&mut self, step: &'static str) {
        self.end();
        self.running = self.timed().then(|| (step, Instant::now()));
    }

    pub(super) fn end(&mut self) {
        if let Some((step, start)) = self.running.take() {
            self.done.push((step, start.elapsed()));
        }
    }

    /// End the code step; the passes inside it took `passes`, if they ran.
    pub(super) fn end_code(&mut self, passes: Option<Duration>) {
        self.end();
        self.optimized = Some(passes.is_some());
        if let (Some(passes), Some((_, code))) = (passes, self.done.last_mut()) {
            *code = code.saturating_sub(passes);
            self.done.push(("cli.timing_optimize", passes));
        }
    }

    /// Print the block on stderr. A step that still runs is the one that failed.
    pub(super) fn print(
        mut self,
        target: CompilationTarget,
        profile: Option<Profile>,
        language: DiagnosticLanguage,
    ) {
        let Some(start) = self.start else { return };
        let total = start.elapsed();
        let failed = self.running.is_some();
        self.end();
        let text = |key| language.text(key, &[]);

        let mut heading = heading(target);
        if let Some(profile) = profile {
            let name = [("profile", profile.name().to_string())];
            heading = format!("{heading}, {}", language.text("cli.timing_profile", &name));
        }
        if let Some(optimized) = self.optimized {
            let key = if optimized {
                "cli.timing_optimized"
            } else {
                "cli.timing_not_optimized"
            };
            heading = format!("{heading}, {}", text(key));
        }

        let last = self.done.len().checked_sub(1).filter(|_| failed);
        let mut rows: Vec<(String, Duration, String)> = Vec::new();
        for (at, (step, time)) in self.done.iter().enumerate() {
            let note = if Some(at) == last {
                format!("  {}", text("cli.timing_failed"))
            } else {
                String::new()
            };
            rows.push((text(step), *time, note));
        }
        rows.push((text("cli.timing_total"), total, String::new()));
        let width = rows.iter().map(|row| row.0.chars().count()).max();
        let width = width.unwrap_or(0);
        eprintln!("{heading}");
        for (name, time, note) in rows {
            let time = time.as_secs_f64() * 1000.0;
            eprintln!("  {name:width$} {time:9.1} ms{note}");
        }
    }
}

fn heading(target: CompilationTarget) -> String {
    match target {
        CompilationTarget::Native => {
            let triple = inkwell::targets::TargetMachine::get_default_triple();
            format!("native {}", triple.as_str().to_string_lossy())
        }
        CompilationTarget::Freestanding { .. } => {
            format!("freestanding {}", target.llvm_triple())
        }
        CompilationTarget::Wasm => format!("wasm {}", target.llvm_triple()),
    }
}
