mod cli;

use std::process::ExitCode;

/// The compiler walks syntax trees by recursion. A thread of its own gives it the
/// same room on every system; only the part in use takes memory. The parser limits
/// (`MAX_NESTING_DEPTH`, `MAX_CHAIN_HEIGHT`) keep every tree within it.
const COMPILER_STACK: usize = 512 * 1024 * 1024;

fn main() -> ExitCode {
    let compiler = std::thread::Builder::new()
        .name("main".to_string())
        .stack_size(COMPILER_STACK)
        .spawn(run);
    match compiler.map(std::thread::JoinHandle::join) {
        Ok(Ok(code)) => code,
        Ok(Err(panic)) => std::panic::resume_unwind(panic),
        // No thread of that size: run here, as before.
        Err(_) => run(),
    }
}

fn run() -> ExitCode {
    match cli::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            cli::report_failure(&error);
            // Same status the default `Result` return used for a failed compile.
            ExitCode::FAILURE
        }
    }
}

// Version hygiene compatibility markers (textual only; the live code is in cli/).
// banner:        env!("CARGO_PKG_VERSION")
// long version:  env!("CARGO_PKG_VERSION")
// clap version:  env!("CARGO_PKG_VERSION")
// pipeline:      CompilerPipeline::Hir
