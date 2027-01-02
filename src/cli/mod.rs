//! CLI front end: clap argument parsing and command dispatch for the binary only. Never holds compiler logic; call driver entry points. Add new subcommands to Commands here.
use anyhow::Result;
use clap::{CommandFactory, Parser as ClapParser, Subcommand};
use logicodex::driver::{self, DiagnosticLanguage, Output, Profile};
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
        value_parser = ["ms", "en", "both"],
        help = "Language of compiler diagnostics: ms, en or both (default: English) [default: en]"
    )]
    lang: Option<String>,
    #[command(subcommand)]
    command: Option<Commands>,
}

static DIAGNOSTIC_LANGUAGE: std::sync::OnceLock<DiagnosticLanguage> = std::sync::OnceLock::new();

fn diagnostic_language() -> DiagnosticLanguage {
    DIAGNOSTIC_LANGUAGE
        .get()
        .copied()
        .unwrap_or(DiagnosticLanguage::En)
}

/// `--lang`, else `LOGICODEX_LANG`, else English.
fn selected_language(flag: Option<&str>) -> Result<DiagnosticLanguage> {
    let value = match flag {
        Some(value) => value.to_string(),
        None => match std::env::var_os("LOGICODEX_LANG") {
            None => "en".to_string(),
            Some(value) => value.to_string_lossy().into_owned(),
        },
    };
    if !["ms", "en", "both"].contains(&value.as_str()) {
        return Err(
            messages::CatalogError::new("cli.invalid_language_env", &[("value", value)]).into(),
        );
    }
    Ok(DiagnosticLanguage::parse(&value))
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
        #[arg(long, help = "Do not optimize native and freestanding builds")]
        no_optimize: bool,
        #[arg(
            short = 's',
            long,
            help = "Write a plan for runtime memory-integrity checks; no check is done"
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
        #[arg(short, long, help = "Print no status lines; errors and warnings stay")]
        quiet: bool,
        #[arg(long, help = "Print the time of each step on stderr after the work")]
        timings: bool,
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
        #[arg(
            long,
            value_parser = ["bare", "std", "safe", "actor", "service"],
            help = "Also refuse what `compile` refuses because of this profile; code generation and linking are not tried"
        )]
        profile: Option<String>,
        #[arg(short, long, help = "Print no status lines; errors and warnings stay")]
        quiet: bool,
        #[arg(long, help = "Print the time of each step on stderr after the work")]
        timings: bool,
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
    #[command(about = "Run a default tool: list, sort, count, tolerance or bytes")]
    Tool {
        #[arg(
            value_name = "NAME_AND_ARGS",
            trailing_var_arg = true,
            allow_hyphen_values = true
        )]
        words: Vec<std::ffi::OsString>,
    },
}

pub(crate) fn report_failure(error: &anyhow::Error) {
    eprintln!("{}", diagnostic_language().failure(error));
}

pub(crate) fn run() -> Result<()> {
    let cli = Cli::parse();
    let _ = DIAGNOSTIC_LANGUAGE.set(selected_language(cli.lang.as_deref())?);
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
            no_optimize,
            secure,
            target,
            profile,
            grant,
            quiet,
            timings,
        }) => {
            let profile = Profile::parse(&profile)?;
            driver::compile(
                &file,
                output,
                dict.as_deref(),
                emit_ir,
                object_only,
                no_optimize,
                secure,
                &target,
                profile,
                &grant,
                None,
                Output {
                    language: diagnostic_language(),
                    quiet,
                    timings,
                },
            )
        }
        Some(Commands::Check {
            file,
            dict,
            target,
            grant,
            profile,
            quiet,
            timings,
        }) => {
            let target = CompilationTarget::parse(&target)?;
            let profile = profile.as_deref().map(Profile::parse).transpose()?;
            let language = diagnostic_language();
            let report = Output {
                language,
                quiet,
                timings,
            };
            driver::report_check(&file, target, profile, report, || {
                driver::validate_file(&file, dict.as_deref(), target, &grant, profile, language)
            })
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
        Some(Commands::Tool { words }) => {
            std::process::exit(driver::run_tool(&words, diagnostic_language()))
        }
        None => {
            println!("{LOGICODEX_LOGO}\n");
            Cli::command().print_help()?;
            println!();
            Ok(())
        }
    }
}
