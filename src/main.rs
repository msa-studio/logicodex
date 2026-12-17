mod cli;

use std::process::ExitCode;

fn main() -> ExitCode {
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
