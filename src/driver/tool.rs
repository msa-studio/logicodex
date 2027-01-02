//! `logicodex tool`: the embedded default tools, built in a private temporary folder and run.
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{
    catalog_error, compile_pipeline, exit_code, link_executable, target_class_for_triple,
    CompilationTarget, DiagnosticLanguage, LinkSpec, Profile, Steps,
};
use crate::{os, semantic_gate};

/// The command or the arguments are wrong.
const EXIT_ARGUMENT: i32 = 2;
/// The tool could not be built or started.
const EXIT_NOT_RUN: i32 = 8;
const PATH_BYTES: usize = 4096;
const WORD_BYTES: usize = 64;

const LINES: &str = include_str!("../../tools/ldx/lines.ldx");

struct Tool {
    name: &'static str,
    module: &'static str,
    main: &'static str,
    /// Catalog key of the help text; its first line is the usage line.
    help: &'static str,
    /// Byte limit of each argument; the program itself rejects further ones.
    limits: &'static [usize],
}

macro_rules! tool {
    ($name:literal, $help:literal, $limits:expr) => {
        Tool {
            name: $name,
            module: include_str!(concat!("../../tools/ldx/", $name, ".ldx")),
            main: include_str!(concat!("../../tools/ldx/", $name, "_main.ldx")),
            help: $help,
            limits: $limits,
        }
    };
}

const TOOLS: [Tool; 4] = [
    tool!("sort", "cli.tool_help_sort", &[PATH_BYTES, WORD_BYTES]),
    tool!("count", "cli.tool_help_count", &[PATH_BYTES]),
    tool!(
        "tolerance",
        "cli.tool_help_tolerance",
        &[PATH_BYTES, WORD_BYTES, WORD_BYTES]
    ),
    tool!("bytes", "cli.tool_help_bytes", &[PATH_BYTES]),
];

/// Run `logicodex tool WORDS`; returns the process exit code.
pub fn run_tool(words: &[OsString], language: DiagnosticLanguage) -> i32 {
    let Some((name, args)) = words.split_first() else {
        print_list(language, &mut std::io::stdout());
        return 0;
    };
    if name == "list" {
        if args.is_empty() {
            print_list(language, &mut std::io::stdout());
            return 0;
        }
        return reject(language, "cli.tool_list_extra_word", &[]);
    }
    let Some(tool) = TOOLS.iter().find(|tool| name == tool.name) else {
        let code = reject(
            language,
            "cli.tool_unknown",
            &[("name", name.to_string_lossy().into_owned())],
        );
        print_list(language, &mut std::io::stderr());
        return code;
    };
    if args.is_empty() {
        for language in each_language(language) {
            let help = language.text(tool.help, &[]);
            let usage = help.lines().next().unwrap_or_default().to_string();
            reject(*language, "cli.tool_usage", &[("usage", usage)]);
        }
        return EXIT_ARGUMENT;
    }
    if let [only] = args {
        if only == "--help" || only == "-h" {
            print_text(language, tool.help, &mut std::io::stdout());
            return 0;
        }
    }
    let mut input = Vec::new();
    for (at, arg) in args.iter().enumerate() {
        let bytes = arg.as_bytes();
        if bytes.iter().any(|b| matches!(b, b'\r' | b'\n')) {
            return reject(language, "cli.tool_argument_line_end", &[]);
        }
        if let Some(&limit) = tool.limits.get(at) {
            if bytes.len() > limit {
                return reject(
                    language,
                    "cli.tool_argument_too_long",
                    &[
                        ("name", tool.name.to_string()),
                        ("limit", limit.to_string()),
                    ],
                );
            }
        }
        input.extend_from_slice(bytes);
        input.push(b'\n');
    }
    match build_and_run(tool, &input, language) {
        Ok(code) => code,
        Err(error) => {
            report(language, &error);
            EXIT_NOT_RUN
        }
    }
}

fn reject(language: DiagnosticLanguage, key: &str, fields: &[(&str, String)]) -> i32 {
    report(language, &catalog_error(key, fields));
    EXIT_ARGUMENT
}

/// `both` is Malay, then English.
fn each_language(language: DiagnosticLanguage) -> &'static [DiagnosticLanguage] {
    match language {
        DiagnosticLanguage::Ms => &[DiagnosticLanguage::Ms],
        DiagnosticLanguage::En => &[DiagnosticLanguage::En],
        DiagnosticLanguage::Both => &[DiagnosticLanguage::Ms, DiagnosticLanguage::En],
    }
}

/// `both` prints one block for each language, each with its headings.
fn report(language: DiagnosticLanguage, error: &anyhow::Error) {
    for language in each_language(language) {
        eprintln!("{}", language.failure(error));
    }
}

/// A multi-line text; `both` prints Malay, a gap, then English.
fn print_text(language: DiagnosticLanguage, key: &str, out: &mut dyn Write) {
    let text = if language == DiagnosticLanguage::Both {
        format!(
            "{}\n\n{}",
            DiagnosticLanguage::Ms.text(key, &[]),
            DiagnosticLanguage::En.text(key, &[])
        )
    } else {
        language.text(key, &[])
    };
    // A closed pipe is not an error of the help text.
    let _ = writeln!(out, "{text}");
}

fn print_list(language: DiagnosticLanguage, out: &mut dyn Write) {
    print_text(language, "cli.tool_list", out);
}

/// The private temporary folder; removed on drop unless already gone.
pub(super) struct Scratch(Option<PathBuf>);

impl Scratch {
    pub(super) fn path(&self) -> PathBuf {
        self.0.clone().unwrap_or_default()
    }

    pub(super) fn new() -> anyhow::Result<Self> {
        let base = std::env::temp_dir();
        let mut random = [0u8; 16];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut source| source.read_exact(&mut random))
            .map_err(|error| temp_failed(&base, error))?;
        let path = base.join(format!(
            "logicodex_tool_{:032x}",
            u128::from_ne_bytes(random)
        ));
        create_private_dir(&path).map_err(|error| temp_failed(&path, error))?;
        Ok(Self(Some(path)))
    }

    fn remove(&mut self) {
        if let Some(path) = &self.0 {
            if std::fs::remove_dir_all(path).is_ok() {
                self.0 = None;
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        self.remove();
    }
}

fn temp_failed(path: &Path, error: std::io::Error) -> anyhow::Error {
    catalog_error(
        "cli.tool_temp_failed",
        &[
            ("path", path.display().to_string()),
            ("error", error.to_string()),
        ],
    )
}

/// Fails if `path` exists in any form, a symlink included.
fn create_private_dir(path: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new().mode(0o700).create(path)?;
    // The umask may have removed owner bits. Remove the directory if this
    // second step fails, so every failed creation attempt cleans up after
    // itself.
    if let Err(error) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)) {
        let _ = std::fs::remove_dir_all(path);
        return Err(error);
    }
    Ok(())
}

fn build_and_run(tool: &Tool, input: &[u8], language: DiagnosticLanguage) -> anyhow::Result<i32> {
    let triple = inkwell::targets::TargetMachine::get_default_triple();
    let triple = triple.as_str().to_string_lossy().into_owned();
    if target_class_for_triple(CompilationTarget::Native, &triple)
        != semantic_gate::TargetClass::HostedLinuxX86_64
    {
        return Err(catalog_error("cli.tool_unsupported_host", &[]));
    }

    let mut scratch = Scratch::new()?;
    let dir = scratch.path();
    let write = |name: String, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|error| temp_failed(&path, error))
    };
    write("lines.ldx".to_string(), LINES)?;
    write(format!("{}.ldx", tool.name), tool.module)?;
    write(format!("{}_main.ldx", tool.name), tool.main)?;
    write("tool.runtime.s".to_string(), os::runtime_assembly())?;

    let object = dir.join("tool.o");
    let executable = dir.join("tool");
    compile_pipeline(
        &dir.join(format!("{}_main.ldx", tool.name)),
        None,
        &object,
        false,
        false,
        false,
        CompilationTarget::Native,
        Profile::Std,
        &["console".to_string(), "storage.read".to_string()],
        None,
        language,
        &mut Steps::new(false),
    )?;
    link_executable(
        &object,
        &dir.join("tool.runtime.s"),
        &executable,
        &LinkSpec::default(),
        true,
    )?;

    let start_failed = |error: std::io::Error| {
        catalog_error(
            "cli.tool_start_failed",
            &[
                ("path", executable.display().to_string()),
                ("error", error.to_string()),
            ],
        )
    };
    let mut child = Command::new(&executable)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(start_failed)?;
    // Before the arguments are sent; `Drop` retries after the program ends.
    scratch.remove();
    if let Some(mut stdin) = child.stdin.take() {
        // The tool may end without reading everything; its exit code says why.
        let _ = stdin.write_all(input);
    }
    let status = child.wait().map_err(start_failed)?;
    Ok(exit_code(status).unwrap_or(EXIT_NOT_RUN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_sources_are_the_repository_files_byte_for_byte() {
        let live = |file: String| {
            std::fs::read(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tools/ldx")
                    .join(file),
            )
            .expect("tool source")
        };
        assert_eq!(LINES.as_bytes(), live("lines.ldx".into()));
        for tool in &TOOLS {
            assert_eq!(tool.module.as_bytes(), live(format!("{}.ldx", tool.name)));
            assert_eq!(
                tool.main.as_bytes(),
                live(format!("{}_main.ldx", tool.name))
            );
        }
    }

    #[test]
    fn an_existing_folder_or_symlink_is_an_error() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let base = std::env::temp_dir().join(format!("ldx_tool_unit_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("there")).expect("folder");
        symlink(base.join("there"), base.join("link")).expect("symlink");
        symlink(base.join("absent"), base.join("dangling")).expect("symlink");
        for name in ["there", "link", "dangling"] {
            assert!(create_private_dir(&base.join(name)).is_err(), "{name}");
        }
        assert!(!base.join("absent").exists());
        create_private_dir(&base.join("new")).expect("new folder");
        let mode = std::fs::metadata(base.join("new")).expect("metadata");
        assert_eq!(mode.permissions().mode() & 0o777, 0o700);
        std::fs::remove_dir_all(&base).expect("clean");
    }
}
