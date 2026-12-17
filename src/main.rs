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
