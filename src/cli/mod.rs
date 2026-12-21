//! CLI front end: clap argument parsing and command dispatch for the binary only. Never holds compiler logic; call driver entry points. Add new subcommands to Commands here.
use anyhow::Result;
use clap::{CommandFactory, Parser as ClapParser, Subcommand};
use logicodex::driver::{self, DiagnosticLanguage, Profile};
use logicodex::messages;
use logicodex::os::target::CompilationTarget;
use std::path::PathBuf;

const LOGICODEX_LOGO: &str = concat!(
    r#"=========================================================
  _                 _               _
 | |    ___   __ _ (_)  ___  ___   __| |  ___ __  __
 | |   / _ \ / _` || | / __|/ _ \ / _` | / _ \ \/ /
 | |__| (_) | (_| || || (__| (_) | (_| ||  __/ >  <
 |_____\___/ \__, ||_| \___|\___/ \__,_| \___|/_/\_\
             |___/
             [ LOGICODEX COMPILER v"#,
    env!("CARGO_PKG_VERSION"),
    r#" ]
             [ DETERMINISTIC SYSTEMS PLATFORM   ]
=========================================================
Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)"#,
);

const LOGICODEX_LONG_VERSION: &str = concat!(
    r#"=========================================================
  _                 _               _
 | |    ___   __ _ (_)  ___  ___   __| |  ___ __  __
 | |   / _ \ / _` || | / __|/ _ \ / _` | / _ \ \/ /
 | |__| (_) | (_| || || (__| (_) | (_| ||  __/ >  <
 |_____\___/ \__, ||_| \___|\___/ \__,_| \___|/_/\_\
             |___/
             [ LOGICODEX COMPILER v"#,
    env!("CARGO_PKG_VERSION"),
    r#" ]
             [ DETERMINISTIC SYSTEMS PLATFORM   ]
=========================================================
Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
logicodex "#,
    env!("CARGO_PKG_VERSION"),
    r#"
Security Roadmap: deterministic systems platform with capability fabric"#,
);

#[derive(Debug, ClapParser)]
#[command(
    name = "logicodex",
    version = env!("CARGO_PKG_VERSION"),
    long_version = LOGICODEX_LONG_VERSION,
    about = "Native compiler for the Logicodex programming language by Mohamad Supardi Abdul",
    before_help = LOGICODEX_LOGO
)]
struct Cli {
    #[arg(
        long,
        global = true,
        value_name = "LANG",
        default_value = "both",
        value_parser = ["ms", "en", "both"],
        help = "Language of compiler diagnostics: ms, en or both (default: Malay then English)"
    )]
    lang: String,
    #[command(subcommand)]
    command: Option<Commands>,
}

static DIAGNOSTIC_LANGUAGE: std::sync::OnceLock<DiagnosticLanguage> = std::sync::OnceLock::new();

fn diagnostic_language() -> DiagnosticLanguage {
    DIAGNOSTIC_LANGUAGE
        .get()
        .copied()
        .unwrap_or(DiagnosticLanguage::Both)
}

#[derive(Debug, Subcommand)]
enum Commands {
    #[command(about = "Print the official Logicodex terminal logo")]
    Logo,
    Compile {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(short, long, value_name = "OUTPUT")]
        output: Option<PathBuf>,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
        #[arg(long)]
        emit_ir: bool,
        #[arg(long, help = "Stop after generating the native object file")]
        object_only: bool,
        #[arg(
            short = 's',
            long,
            help = "Emit the planned runtime memory-integrity attestation notes for the current security roadmap"
        )]
        secure: bool,
        #[arg(long, default_value = "native", value_parser = ["native", "host", "freestanding", "wasm"], help = "Select target: native, freestanding, or wasm (WebAssembly)")]
        target: String,
        #[arg(
            long,
            default_value = "std",
            value_parser = ["bare", "std", "safe", "actor", "service"],
            help = "Runtime profile: bare, std (default), safe, actor, service"
        )]
        profile: String,
        #[arg(
            long,
            value_delimiter = ',',
            value_name = "CAPABILITY",
            help = "Grants authorize I/O at compile time. They are not a runtime sandbox: a compiled program performs the I/O its source contains. Capabilities: console, storage.read, storage.write (comma separated)"
        )]
        grant: Vec<String>,
    },
    Check {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
        #[arg(long, default_value = "native", value_parser = ["native", "host", "freestanding", "wasm"], help = "Select target: native, freestanding, or wasm (WebAssembly)")]
        target: String,
        #[arg(
            long,
            value_delimiter = ',',
            value_name = "CAPABILITY",
            help = "Grants authorize I/O at compile time. They are not a runtime sandbox: a compiled program performs the I/O its source contains. Capabilities: console, storage.read, storage.write (comma separated)"
        )]
        grant: Vec<String>,
    },
    #[command(about = "Build and run the native `test function` tests of a file (PR-23 TF-1)")]
    Test {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
        #[arg(long, default_value = "native", value_parser = ["native", "host", "freestanding", "wasm"], help = "Target; tests run natively on hosted Linux x86_64 only")]
        target: String,
        #[arg(
            long,
            value_delimiter = ',',
            value_name = "CAPABILITY",
            help = "Grants authorize I/O at compile time. They are not a runtime sandbox: a compiled program performs the I/O its source contains. Capabilities: console, storage.read, storage.write (comma separated)"
        )]
        grant: Vec<String>,
    },
    #[command(
        name = "self-check",
        hide = true,
        about = "Run the compiler self-check: validate FILE, then check the built-in compatibility subsystem"
    )]
    SelfCheck {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
    },
    Tokens {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
    },
}

/// Catalog failures print as before (`Error: <chain>`); anything else is an
/// internal compiler error under the bilingual catalog header (A19-1 2.3).
pub(crate) fn report_failure(error: &anyhow::Error) {
    if driver::is_catalog_failure(error) {
        eprintln!("Error: {error:?}");
    } else {
        eprintln!("{}", messages::render_internal_error(error));
    }
}

pub(crate) fn run() -> Result<()> {
    let cli = Cli::parse();
    let _ = DIAGNOSTIC_LANGUAGE.set(DiagnosticLanguage::parse(&cli.lang));
    match cli.command {
        Some(Commands::Logo) => {
            println!("{LOGICODEX_LOGO}");
            Ok(())
        }
        Some(Commands::Compile {
            file,
            output,
            dict,
            emit_ir,
            object_only,
            secure,
            target,
            profile,
            grant,
        }) => {
            let profile = Profile::parse(&profile)?;
            driver::compile(
                &file,
                output,
                dict.as_deref(),
                emit_ir,
                object_only,
                secure,
                &target,
                profile,
                &grant,
                None,
                diagnostic_language(),
            )
        }
        Some(Commands::Check {
            file,
            dict,
            target,
            grant,
        }) => {
            {
                let target = CompilationTarget::parse(&target)?;
                let _ = driver::validate_file(
                    &file,
                    dict.as_deref(),
                    target,
                    &grant,
                    diagnostic_language(),
                )?;
            }
            println!("{}: semantic validation succeeded", file.display());
            Ok(())
        }
        Some(Commands::Test {
            file,
            dict,
            target,
            grant,
        }) => driver::run_native_tests(
            &file,
            dict.as_deref(),
            &target,
            &grant,
            diagnostic_language(),
        ),
        Some(Commands::SelfCheck { file, dict }) => {
            driver::self_check(&file, dict.as_deref(), diagnostic_language())
        }
        Some(Commands::Tokens { file, dict }) => driver::print_tokens(&file, dict.as_deref()),
        None => {
            println!("{LOGICODEX_LOGO}\n");
            Cli::command().print_help()?;
            println!();
            Ok(())
        }
    }
}
