use clap::{CommandFactory, Parser as ClapParser, Subcommand};

// Semantic lifecycle boundary:
// - HIR lowering + semantic_gate own canonical semantic validation.
// - semantic::Analyzer is retained as LegacyReferenceOnly.
// - selected semantic types remain imported by non-canonical subsystems.
use std::fs;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report_failure(&error);
            // Same status the default `Result` return used for a failed compile.
            ExitCode::FAILURE
        }
    }
}
