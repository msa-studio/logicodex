//! LEX-BC Stage 3 Card 7b: `logicodex tool`.
//!
//! Authority: `OD-LEX-BC-STAGE3-02`
//! (`docs/governance/lex-bc-stage3-owner-decision-tools-20261229.md`).
//! Owner answers: 1A, 2C, 3A plus an addition, 4A. This header is the resolved
//! contract and is meant to be carried into the PR body.
//!
//! # Command (decision section 3)
//!
//! * `logicodex tool`, `tool list`, `tool sort|count|tolerance|bytes ARGS`.
//! * The sources are embedded in the compiler binary. They are written to a new
//!   private temporary folder, built by the normal compile path, run in the
//!   user's current folder, and the folder is removed. No repository and no
//!   `LOGICODEX_STD` are needed. `tools/ldx/lines.ldx` is private: not a tool.
//! * The language has no program arguments: they are sent to the program's
//!   standard input, one per line, and it is closed.
//! * One additive subcommand. No existing command, option, output or exit code
//!   changes. No cache, plug-in, download or user-installed tool. No new
//!   dependency.
//!
//! # Resolved rules (owner, binding)
//!
//! * Top-level `logicodex help` shows `tool` with one description line. A
//!   successor MOD-BC baseline is committed later under
//!   `research/mod_bc/baseline-history/LEX-STAGE3-CARD7B/`; only top-level
//!   command-list records may change, and a per-subcommand help record may be
//!   added only if the harness lists subcommands. If `check`, `gate_check`,
//!   `run`, `hir` or `ir` records change, STOP.
//! * New CLI-only exit 8: the tool could not be built or started (build, linker,
//!   temporary folder, start, unsupported host). Tool exit codes 0..7 pass
//!   unchanged. An invalid value or line stays 1. A wrong tool name or wrong
//!   arguments rejected by the command are 2. Existing commands are unchanged.
//!   A tool ended by a signal returns 128 + signal.
//! * The temporary folder is 0700, new and unpredictable; an existing folder or
//!   a symlink is an error. It is removed after the program starts, before the
//!   arguments are sent and before waiting; if that removal fails, it is removed
//!   after the program ends. A RAII guard removes it after a build error.
//!   LIMITATION: only a kill during the short build may leave it behind.
//! * All words after the tool name belong to the tool, including `-5`, `--lang`
//!   and a file name with a leading dash; global options go before `tool`.
//!   `tool sort --help` or `-h` as the only tool word shows the help of `sort`
//!   with its limits and exit codes and exits 0; a file of that name is reached
//!   as `./--help`. No tool arguments: usage on standard error, exit 2.
//!
//! # Choices this test pins that the owner text does not state (reviewer: check)
//!
//! * The unknown-name list, the usage and every failure go to standard error;
//!   `tool list` and per-tool help go to standard output.
//! * `tool list WORD` is exit 2.
//! * In `tool list`, the entry of a tool starts with its name; its arguments are
//!   named `file`, and `min`, `max` for `tolerance` (English).
//! * Per-tool help lists each exit code at the start of its own line, 8 included.
//!   Limits: `sort` 10,000 numbers, `count` 1,000 lines and 64 bytes, `sort`
//!   and `tolerance` 4096 bytes per line.
//! * "Too long" is the capacity of the program's buffers: 4096 bytes for the
//!   file, 64 bytes for `find`, `min` and `max`. A CR, like an LF, is a line end.
//! * The temporary folder is made directly under `TMPDIR`.
//!
//! # Not observable from outside the binary (reviewer: check in the source)
//!
//! * "An existing folder or symlink is an error": the name cannot be guessed, so
//!   no collision can be planted. Create with a non-recursive, mode 0700 call.
//! * "Unsupported host" cannot be produced on Linux x86_64; its test is compiled
//!   only for other hosts.
//!
//! Every expected value is a hand calculation or a Rust model, never compiler
//! output. The frozen help texts are the output of base 2c6a5d8.

#![cfg(unix)]

use std::io::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const TIME_LIMIT: Duration = Duration::from_secs(120);
const TOOLS: [&str; 4] = ["sort", "count", "tolerance", "bytes"];
const CLAP_UNKNOWN: &str = "unrecognized subcommand";

// ---- Harness ----

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("ldx_card7b_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create directory");
        Self(path.canonicalize().expect("canonical directory"))
    }

    fn path(&self, file: &str) -> PathBuf {
        self.0.join(file)
    }

    fn write(&self, file: &str, content: impl AsRef<[u8]>) {
        std::fs::write(self.path(file), content).expect("write file");
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.path(file)).unwrap_or_default()
    }

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .expect("read directory")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug)]
struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
    pid: u32,
}

/// Runs with output in files, so a large output cannot block the child.
fn finish(mut command: Command, stdin: &str) -> Ran {
    let logs = Dir::new();
    let file = |name: &str| std::fs::File::create(logs.path(name)).expect("create log");
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(file("out"))
        .stderr(file("err"))
        .spawn()
        .expect("spawn");
    let pid = child.id();
    let _ = child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin.as_bytes());
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait") {
            break status;
        }
        if start.elapsed() > TIME_LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{command:?} did not end within {TIME_LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let read =
        |n: &str| String::from_utf8_lossy(&std::fs::read(logs.path(n)).unwrap()).into_owned();
    Ran {
        code: status.code(),
        out: read("out"),
        err: read("err"),
        pid,
    }
}

/// An empty current folder and an empty `TMPDIR`, both outside the repository.
struct Sandbox {
    cwd: Dir,
    tmp: Dir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            cwd: Dir::new(),
            tmp: Dir::new(),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
        command
            .args(args)
            .current_dir(&self.cwd.0)
            .env("TMPDIR", &self.tmp.0)
            .env_remove("LOGICODEX_LANG")
            .env_remove("LOGICODEX_STD")
            .env_remove("LOGICODEX_LINKER")
            .env_remove("LOGICODEX_VERBOSE_LINK");
        command
    }

    fn run(&self, args: &[&str]) -> Ran {
        finish(self.command(args), "")
    }

    fn assert_clean(&self, case: &str) {
        assert_eq!(
            self.tmp.entries(),
            Vec::<String>::new(),
            "{case}: left in TMPDIR"
        );
    }
}

fn ran_tool(args: &[&str]) -> Ran {
    let sandbox = Sandbox::new();
    sandbox.run(args)
}

// ---- Fake linker and fake program (through the existing LOGICODEX_LINKER) ----

/// Written by a child process, so this process never holds it open for writing
/// while another test thread forks (ETXTBSY).
fn write_script(path: &Path, text: &str) {
    let mut child = Command::new("sh")
        .args(["-c", "cat > \"$0\" && chmod 700 \"$0\""])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("spawn sh");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("write script");
    assert!(child.wait().expect("wait").success());
}

const FAKE_LINKER: &str = r#"#!/bin/sh
out=; prev=
for a in "$@"; do [ "$prev" = "-o" ] && out="$a"; prev="$a"; done
rel=${out#"$TMPDIR"/}
top="$TMPDIR/${rel%%/*}"
[ -n "$FAKE_LOG" ] && echo "$(stat -c %a "$top") $top" >> "$FAKE_LOG"
[ -n "$FAKE_SOURCES" ] && find "$top" -name '*.ldx' -exec cp {} "$FAKE_SOURCES"/ \;
case "$FAKE_LINK" in
  fail) echo FAKE-LINK-OUT; echo FAKE-LINK-ERR >&2; exit 3 ;;
  nothing) exit 0 ;;
  noexec) : > "$out"; chmod 600 "$out"; exit 0 ;;
  badinterp) printf '#!/nonexistent/interpreter\n' > "$out"; chmod 700 "$out"; exit 0 ;;
  hang) : > "$FAKE_HELD"
        n=0
        while [ ! -e "$FAKE_RELEASE" ] && [ $n -lt 600 ]; do sleep 0.05; n=$((n+1)); done
        exit 1 ;;
  noisy) echo FAKE-LINK-OUT; echo FAKE-LINK-ERR >&2 ;;
esac
cp "$FAKE_CHILD" "$out" && chmod 700 "$out"
if [ "$FAKE_LINK" = locked ]; then
  mkdir "$top/locked" && : > "$top/locked/file" && chmod 500 "$top/locked"
fi
"#;

/// Reports what it saw, then ends as the environment says.
const FAKE_PROGRAM: &str = r#"
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

int main(void) {
    char self[8192], cwd[8192], top[8192], locked[8300];
    static char in[1 << 18];
    ssize_t n = readlink("/proc/self/exe", self, sizeof self - 1);
    self[n < 0 ? 0 : n] = 0;
    const char *tmp = getenv("TMPDIR");
    size_t root = strlen(tmp) + 1;
    snprintf(top, sizeof top, "%s", self);
    char *slash = strchr(top + root, '/');
    if (slash) *slash = 0;

    size_t len = fread(in, 1, 1, stdin);
    /* The first byte of the arguments has arrived: is the folder still there? */
    int present = access(top, F_OK) == 0;
    len += fread(in + len, 1, sizeof in - len, stdin);

    const char *report = getenv("FAKE_REPORT");
    if (report) {
        FILE *f = fopen(report, "w");
        fprintf(f, "folder=%d\ncwd=%s\n", present, getcwd(cwd, sizeof cwd));
        fprintf(f, "stdin=");
        fwrite(in, 1, len, f);
        fclose(f);
    }
    snprintf(locked, sizeof locked, "%s/locked", top);
    chmod(locked, 0700);
    if (getenv("FAKE_OUT")) fputs(getenv("FAKE_OUT"), stdout);
    if (getenv("FAKE_ERR")) fputs(getenv("FAKE_ERR"), stderr);
    fflush(NULL);
    if (getenv("FAKE_SIGNAL")) {
        int sig = atoi(getenv("FAKE_SIGNAL"));
        signal(sig, SIG_DFL);
        raise(sig);
    }
    return getenv("FAKE_EXIT") ? atoi(getenv("FAKE_EXIT")) : 0;
}
"#;

/// (linker script, program it "links").
fn fakes() -> &'static (PathBuf, PathBuf) {
    static FAKES: OnceLock<(Dir, (PathBuf, PathBuf))> = OnceLock::new();
    &FAKES
        .get_or_init(|| {
            let dir = Dir::new();
            let linker = dir.path("linker");
            write_script(&linker, FAKE_LINKER);
            dir.write("program.c", FAKE_PROGRAM);
            let program = dir.path("program");
            let status = Command::new("cc")
                .arg(dir.path("program.c"))
                .arg("-o")
                .arg(&program)
                .status()
                .expect("run cc");
            assert!(status.success(), "the fake program did not compile");
            (dir, (linker, program))
        })
        .1
}

/// A sandbox whose tool is "linked" by the fake linker.
struct Fake {
    sandbox: Sandbox,
    notes: Dir,
}

impl Fake {
    fn new() -> Self {
        Self {
            sandbox: Sandbox::new(),
            notes: Dir::new(),
        }
    }

    fn command(&self, args: &[&str], env: &[(&str, &str)]) -> Command {
        let (linker, program) = fakes();
        let mut command = self.sandbox.command(args);
        command
            .env("LOGICODEX_LINKER", linker)
            .env("FAKE_CHILD", program)
            .env("FAKE_LOG", self.notes.path("log"))
            .env("FAKE_REPORT", self.notes.path("report"));
        for name in [
            "FAKE_LINK",
            "FAKE_SOURCES",
            "FAKE_OUT",
            "FAKE_ERR",
            "FAKE_EXIT",
            "FAKE_SIGNAL",
        ] {
            command.env_remove(name);
        }
        command.envs(env.iter().copied());
        command
    }

    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> Ran {
        finish(self.command(args, env), "this is not for the tool\n")
    }

    /// (mode, folder) of each build the linker saw.
    fn builds(&self) -> Vec<(String, PathBuf)> {
        self.notes
            .read("log")
            .lines()
            .map(|l| {
                let (mode, dir) = l.split_once(' ').expect("log line");
                (mode.to_string(), PathBuf::from(dir))
            })
            .collect()
    }

    fn report(&self) -> String {
        self.notes.read("report")
    }

    fn program_stdin(&self) -> String {
        let report = self.report();
        let (_, stdin) = report
            .split_once("stdin=")
            .expect("the program did not run");
        stdin.to_string()
    }
}

// ---- Assertions ----

fn done(ran: &Ran, code: i32, out: &str, case: &str) {
    assert!(
        ran.code == Some(code) && ran.out == out,
        "{case}: expected exit {code} and {out:?}, got {ran:?}"
    );
}

fn quiet(ran: &Ran, code: i32, out: &str, case: &str) {
    done(ran, code, out, case);
    assert!(
        ran.err.is_empty(),
        "{case}: standard error is not empty: {ran:?}"
    );
}

/// An exit code, a message from `logicodex tool` or the tool, no result.
fn stops(ran: &Ran, code: i32, case: &str) {
    assert!(
        ran.code == Some(code)
            && ran.out.is_empty()
            && !ran.err.trim().is_empty()
            && !ran.err.contains(CLAP_UNKNOWN),
        "{case}: expected exit {code}, a message and no stdout, got {ran:?}"
    );
}

fn has_number(text: &str, number: u64) -> bool {
    text.replace(',', "")
        .split(|c: char| !c.is_ascii_digit())
        .any(|n| n == number.to_string())
}

fn first_word(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or("")
}

/// The entry of `name`: its line and the lines up to the next entry or a gap.
fn entry(list: &str, name: &str) -> String {
    let mut lines = list.lines().skip_while(|l| first_word(l) != name);
    let mut entry = lines.next().unwrap_or("").to_string();
    for line in lines {
        if line.trim().is_empty() || TOOLS.contains(&first_word(line)) {
            break;
        }
        entry.push('\n');
        entry.push_str(line);
    }
    entry
}

fn is_list(text: &str, case: &str) {
    for name in TOOLS {
        assert!(
            text.lines().any(|l| first_word(l) == name),
            "{case}: no entry for {name}: {text:?}"
        );
    }
    for hidden in ["lines", "sort_main", "count_main"] {
        assert!(
            !text.lines().any(|l| first_word(l) == hidden),
            "{case}: {hidden} is not a tool: {text:?}"
        );
    }
}

fn words(text: &str) -> std::collections::BTreeSet<String> {
    text.split(|c: char| !c.is_alphabetic())
        .filter(|w| w.len() >= 3)
        .map(str::to_lowercase)
        .collect()
}

/// `ms` differs from `en`, and `both` carries the words of both.
fn assert_languages(en: &str, ms: &str, both: &str, case: &str) {
    assert_ne!(en, ms, "{case}: Malay is the English text");
    let (en, ms, both) = (words(en), words(ms), words(both));
    for word in en.symmetric_difference(&ms) {
        assert!(both.contains(word), "{case}: `both` misses {word:?}");
    }
}

// ---- Top-level help and existing commands ----

const COMMANDS: &str = "Commands:
  logo     Print the official Logicodex terminal logo
  compile
  check
  test     Build and run the native `test function` tests of a file (PR-23 TF-1)
  tokens
  help     Print this message or the help of the given subcommand(s)

Options:
      --lang <LANG>  Language of compiler diagnostics: ms, en or both (default: English) [default: en] [possible values: ms, en, both]
  -h, --help         Print help
  -V, --version      Print version";

fn trimmed(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    lines.join("\n").trim_end().to_string()
}

#[test]
fn top_level_help_shows_tool_with_one_description_line() {
    for args in [&["help"][..], &["--help"], &[]] {
        let ran = ran_tool(args);
        assert_eq!(ran.code, Some(0), "{args:?}: {ran:?}");
        let text = trimmed(&ran.out);
        let at = text.find("Commands:").expect("command list");
        let lines: Vec<&str> = text[at..].lines().collect();
        let tool: Vec<usize> = (0..lines.len())
            .filter(|i| first_word(lines[*i]) == "tool")
            .collect();
        assert_eq!(tool.len(), 1, "{args:?}: one `tool` line\n{text}");
        assert!(
            lines[tool[0]].split_whitespace().count() > 2,
            "{args:?}: `tool` has no description\n{text}"
        );
        assert!(
            lines[tool[0] + 1].starts_with("  ") && !lines[tool[0] + 1].starts_with("   "),
            "{args:?}: the description is more than one line\n{text}"
        );
    }
}

/// A guard: passes before the card and must keep passing.
#[test]
fn top_level_help_is_otherwise_unchanged() {
    let text = trimmed(&ran_tool(&["help"]).out);
    let without: Vec<&str> = text[text.find("Commands:").expect("command list")..]
        .lines()
        .filter(|l| first_word(l) != "tool")
        .collect();
    assert_eq!(without.join("\n"), COMMANDS);
}

const LANG_HELP: &str = "--lang <LANG>";
const GRANT_HELP: &str = "Grants authorize I/O at compile time. They are not a runtime sandbox: a compiled program performs the I/O its source contains. Capabilities: console, storage.read, storage.write (comma separated)";

/// Guard: each existing subcommand keeps its arguments and options.
#[test]
fn existing_subcommand_help_is_unchanged() {
    let cases: [(&str, &[&str]); 6] = [
        ("logo", &["--lang", "-h"]),
        (
            "compile",
            &[
                "<FILE>",
                "--lang",
                "-o",
                "--dict",
                "--emit-ir",
                "--object-only",
                "--no-optimize",
                "-s",
                "--target",
                "--profile",
                "--grant",
                "-q",
                "--timings",
                "-h",
            ],
        ),
        (
            "check",
            &[
                "<FILE>",
                "--dict",
                "--lang",
                "--target",
                "--grant",
                "--profile",
                "-q",
                "--timings",
                "-h",
            ],
        ),
        (
            "test",
            &["<FILE>", "--dict", "--lang", "--target", "--grant", "-h"],
        ),
        ("tokens", &["<FILE>", "--dict", "--lang", "-h"]),
        ("self-check", &["<FILE>", "--dict", "--lang", "-h"]),
    ];
    for (name, expected) in cases {
        let ran = ran_tool(&["help", name]);
        assert_eq!(ran.code, Some(0), "{name}: {ran:?}");
        let shown: Vec<&str> = ran
            .out
            .lines()
            .filter(|l| l.starts_with("  "))
            .map(|l| first_word(l).trim_end_matches(','))
            .collect();
        assert_eq!(shown, expected, "{name}:\n{}", ran.out);
        assert!(ran.out.contains(LANG_HELP), "{name}: --lang\n{}", ran.out);
        if expected.contains(&"--grant") {
            assert!(ran.out.contains(GRANT_HELP), "{name}: --grant text");
        }
    }
}

/// Guard: exit codes and output of existing commands.
#[test]
fn existing_commands_keep_their_output_and_exit_codes() {
    let sandbox = Sandbox::new();
    sandbox
        .cwd
        .write("ok.ldx", "function main() -> I64 begin return 0; end\n");
    sandbox.cwd.write("bad.ldx", "print missing;\n");
    done(
        &sandbox.run(&["check", "ok.ldx"]),
        0,
        "ok.ldx: semantic validation succeeded\n",
        "check",
    );
    assert_eq!(sandbox.run(&["check", "bad.ldx"]).code, Some(1));
    assert_eq!(sandbox.run(&["check", "absent.ldx"]).code, Some(1));
    assert_eq!(sandbox.run(&["compile"]).code, Some(2));
    assert_eq!(sandbox.run(&["no-such-command"]).code, Some(2));
    let mut command = sandbox.command(&["compile", "ok.ldx"]);
    command.env("LOGICODEX_LINKER", sandbox.cwd.path("no-linker"));
    assert_eq!(finish(command, "").code, Some(1), "compile without linker");
    let ran = sandbox.run(&["compile", "ok.ldx"]);
    assert_eq!(ran.code, Some(0), "{ran:?}");
    assert!(ran.out.contains("ok"), "compile reports its file: {ran:?}");
}

/// Guard: no new dependency.
#[test]
fn dependencies_are_unchanged() {
    let manifest = include_str!("../Cargo.toml");
    let section = manifest
        .split("[dependencies]\n")
        .nth(1)
        .and_then(|s| s.split("\n[").next())
        .expect("dependencies");
    let names: Vec<&str> = section
        .lines()
        .filter_map(|l| l.split_once('=').map(|(name, _)| name.trim()))
        .collect();
    assert_eq!(
        names,
        [
            "anyhow",
            "clap",
            "clap_lex",
            "inkwell",
            "serde",
            "serde_json",
            "thiserror"
        ]
    );
    assert!(!manifest.contains("[build-dependencies]"));
}

// ---- `tool`, `tool list`, per-tool help, unknown and missing arguments ----

#[test]
fn tool_and_tool_list_show_the_same_tools_without_building() {
    let fake = Fake::new();
    let list = fake.run(&["tool", "list"], &[]);
    assert_eq!(list.code, Some(0), "{list:?}");
    assert!(list.err.is_empty(), "{list:?}");
    is_list(&list.out, "tool list");
    quiet(&fake.run(&["tool"], &[]), 0, &list.out, "bare tool");
    for name in TOOLS {
        let entry = entry(&list.out, name).to_lowercase();
        assert!(entry.contains("file"), "{name}: no arguments: {entry:?}");
        assert!(
            words(&entry).len() >= 3,
            "{name}: no description: {entry:?}"
        );
    }
    let tolerance = entry(&list.out, "tolerance").to_lowercase();
    assert!(
        tolerance.contains("min") && tolerance.contains("max"),
        "{tolerance:?}"
    );
    assert!(fake.builds().is_empty(), "the list must not build");
    fake.sandbox.assert_clean("list");
}

#[test]
fn every_listed_tool_is_available_and_lines_is_not() {
    let list = ran_tool(&["tool", "list"]);
    is_list(&list.out, "tool list");
    for name in TOOLS {
        let fake = Fake::new();
        let ran = fake.run(&["tool", name, "f"], &[]);
        quiet(&ran, 0, "", name);
        assert_eq!(fake.builds().len(), 1, "{name} was not built");
    }
    for name in ["lines", "sort_main", "Sort", "sor", "lines.ldx", "-5", ""] {
        let fake = Fake::new();
        let ran = fake.run(&["tool", name, "f"], &[]);
        stops(&ran, 2, &format!("name {name:?}"));
        assert!(fake.builds().is_empty(), "{name:?} was built");
    }
}

#[test]
fn an_unknown_name_shows_the_list_and_exits_2() {
    for args in [
        &["tool", "nope"][..],
        &["tool", "nope", "a", "b"],
        &["tool", "nope", "--help"],
    ] {
        let ran = ran_tool(args);
        stops(&ran, 2, "unknown name");
        is_list(&ran.err, "unknown name");
    }
    stops(&ran_tool(&["tool", "list", "x"]), 2, "list takes no word");
}

#[test]
fn a_tool_without_arguments_prints_usage_and_exits_2() {
    for name in TOOLS {
        let fake = Fake::new();
        let ran = fake.run(&["tool", name], &[]);
        stops(&ran, 2, name);
        assert!(
            ran.err.contains(name) && ran.err.to_lowercase().contains("file"),
            "{name}: not a usage text: {ran:?}"
        );
        assert!(fake.builds().is_empty(), "{name}: built without arguments");
        fake.sandbox.assert_clean(name);
    }
    let ms = ran_tool(&["--lang", "ms", "tool", "sort"]);
    assert_eq!(ms.code, Some(2), "{ms:?}");
    assert!(ms.err.contains("tool sort FAIL [NOMBOR]"), "{ms:?}");
}

#[test]
fn per_tool_help_shows_limits_and_exit_codes() {
    let cases: [(&str, &[u64], &[u64]); 4] = [
        ("sort", &[10_000, 4096], &[0, 2, 3, 4, 5, 6, 7, 8]),
        ("count", &[1000, 64], &[0, 2, 3, 4, 5, 6, 8]),
        ("tolerance", &[4096], &[0, 1, 2, 3, 4, 5, 6, 8]),
        ("bytes", &[], &[0, 2, 3, 4, 5, 8]),
    ];
    for (name, limits, codes) in cases {
        let fake = Fake::new();
        let ran = fake.run(&["tool", name, "--help"], &[]);
        assert_eq!(ran.code, Some(0), "{name}: {ran:?}");
        assert!(ran.err.is_empty(), "{name}: {ran:?}");
        quiet(&fake.run(&["tool", name, "-h"], &[]), 0, &ran.out, name);
        assert!(ran.out.contains(name), "{name}: {ran:?}");
        for limit in limits {
            assert!(
                has_number(&ran.out, *limit),
                "{name}: limit {limit}\n{}",
                ran.out
            );
        }
        for code in codes {
            assert!(
                ran.out
                    .lines()
                    .any(|l| first_word(l).trim_end_matches(':') == code.to_string()),
                "{name}: no line for exit {code}\n{}",
                ran.out
            );
        }
        assert!(fake.builds().is_empty(), "{name}: help must not build");
    }
}

#[test]
fn help_is_only_the_only_tool_word() {
    for args in [
        &["--help", "x"][..],
        &["-h", "x"],
        &["x", "--help"],
        &["x", "-h"],
    ] {
        let fake = Fake::new();
        let line: Vec<&str> = ["tool", "sort"].iter().chain(args).copied().collect();
        quiet(&fake.run(&line, &[]), 0, "", "not help");
        assert_eq!(fake.program_stdin(), format!("{}\n{}\n", args[0], args[1]));
    }
    for name in ["--help", "-h"] {
        let sandbox = Sandbox::new();
        sandbox.cwd.write(name, "2\n1\n");
        let path = format!("./{name}");
        quiet(&sandbox.run(&["tool", "sort", &path]), 0, "1\n2\n", name);
    }
}

#[test]
fn the_messages_of_the_command_follow_lang() {
    let missing = Dir::new();
    let linker = missing.path("no-linker");
    for args in [
        &["tool", "list"][..],
        &["tool", "nope"],
        &["tool", "sort"],
        &["tool", "sort", "--help"],
        &["tool", "count", "a\nb"],
        &["tool", "count", "f"],
    ] {
        let mut texts = Vec::new();
        for lang in ["en", "ms", "both"] {
            let sandbox = Sandbox::new();
            let line: Vec<&str> = ["--lang", lang].iter().chain(args).copied().collect();
            let mut command = sandbox.command(&line);
            command.env("LOGICODEX_LINKER", &linker);
            let by_flag = finish(command, "");
            let mut command = sandbox.command(args);
            command
                .env("LOGICODEX_LINKER", &linker)
                .env("LOGICODEX_LANG", lang);
            let by_env = finish(command, "");
            assert_eq!(
                (by_flag.code, &by_flag.out, &by_flag.err),
                (by_env.code, &by_env.out, &by_env.err),
                "{lang} {args:?}: --lang and LOGICODEX_LANG differ"
            );
            assert!(!by_flag.err.contains(CLAP_UNKNOWN), "{by_flag:?}");
            if args.ends_with(&["list"]) || args.ends_with(&["nope"]) {
                is_list(&format!("{}{}", by_flag.out, by_flag.err), lang);
            }
            texts.push(by_flag.out + &by_flag.err);
        }
        assert_languages(&texts[0], &texts[1], &texts[2], &format!("{args:?}"));
    }
}

// ---- The real tools ----

#[test]
fn every_tool_succeeds_from_an_empty_folder() {
    let sandbox = Sandbox::new();
    sandbox
        .cwd
        .write("numbers.txt", "30\n5\n18446744073709551615\n5\n");
    sandbox.cwd.write("names.txt", "pear\nfig\npear\n");
    sandbox.cwd.write("readings.txt", "9.80\n10\n10.2\n");
    sandbox.cwd.write("report.txt", "123456789");
    let before = sandbox.cwd.entries();
    let cases: [(&[&str], &str); 5] = [
        (&["sort", "numbers.txt"], "5\n5\n30\n18446744073709551615\n"),
        (&["sort", "numbers.txt", "30"], "found 3\n"),
        (&["count", "names.txt"], "2 pear\n1 fig\n"),
        (
            &["tolerance", "readings.txt", "9.80", "10.20"],
            "total 3\npass 3\nfail 0\ninvalid 0\nlowest 9.8\nhighest 10.2\n",
        ),
        // 49 + ... + 57 = 477; 477 - 256 = 221.
        (
            &["bytes", "report.txt"],
            "bytes 9\nlines 1\nsum 221\ncrc32 3421780262\n",
        ),
    ];
    for (args, expected) in cases {
        let line: Vec<&str> = ["tool"].iter().chain(args).copied().collect();
        for lang in [&[][..], &["--lang", "ms"], &["--lang", "both"]] {
            let line: Vec<&str> = lang.iter().chain(&line).copied().collect();
            quiet(&sandbox.run(&line), 0, expected, &format!("{line:?}"));
            sandbox.assert_clean(args[0]);
        }
    }
    assert_eq!(sandbox.cwd.entries(), before, "a tool only reads");
}

#[test]
fn the_exit_codes_of_the_tools_pass_unchanged() {
    let sandbox = Sandbox::new();
    sandbox.cwd.write("one", "1\n");
    sandbox.cwd.write("mixed", "1\nx\n");
    sandbox.cwd.write("binary", [255u8, b'\n']);
    sandbox.cwd.write("long", format!("{}\n", "a".repeat(65)));
    std::fs::create_dir(sandbox.cwd.path("folder")).expect("folder");

    done(&sandbox.run(&["tool", "count", "one"]), 0, "1 1\n", "0");
    done(
        &sandbox.run(&["tool", "tolerance", "mixed", "0", "5"]),
        1,
        "total 2\npass 1\nfail 0\ninvalid 1\nlowest 1\nhighest 1\n",
        "1: invalid line",
    );
    stops(&sandbox.run(&["tool", "sort", "one", "x"]), 2, "2: find");
    stops(
        &sandbox.run(&["tool", "count", "one", "x"]),
        2,
        "2: surplus",
    );
    stops(
        &sandbox.run(&["tool", "tolerance", "one"]),
        2,
        "2: no limits",
    );
    stops(
        &sandbox.run(&["tool", "tolerance", "one", "2", "1"]),
        2,
        "2: min above max",
    );
    stops(&sandbox.run(&["tool", "bytes", "absent"]), 3, "3");
    stops(&sandbox.run(&["tool", "bytes", "binary"]), 4, "4");
    stops(&sandbox.run(&["tool", "bytes", "folder"]), 5, "5");
    let ran = sandbox.run(&["tool", "count", "long"]);
    stops(&ran, 6, "6");
    assert!(has_number(&ran.err, 1), "the line number: {ran:?}");
    let ran = sandbox.run(&["tool", "sort", "mixed"]);
    stops(&ran, 7, "7");
    assert!(has_number(&ran.err, 2), "the line number: {ran:?}");
    sandbox.assert_clean("tool errors");
}

#[test]
fn file_names_with_spaces_dashes_and_folders_are_relative_to_the_current_folder() {
    let sandbox = Sandbox::new();
    std::fs::create_dir(sandbox.cwd.path("sub dir")).expect("folder");
    for name in [
        "in put.txt",
        "sub dir/in put.txt",
        "-5",
        "-x.txt",
        "--lang",
        "--version",
        "--",
    ] {
        sandbox.cwd.write(name, "7\n");
        quiet(&sandbox.run(&["tool", "sort", name]), 0, "7\n", name);
    }
    sandbox.cwd.write("r", "-7\n");
    done(
        &sandbox.run(&["tool", "tolerance", "r", "-10", "-5"]),
        0,
        "total 1\npass 1\nfail 0\ninvalid 0\nlowest -7\nhighest -7\n",
        "negative limits",
    );
}

#[test]
fn the_repository_decoy_sources_and_logicodex_std_are_not_used() {
    let sandbox = Sandbox::new();
    std::fs::create_dir_all(sandbox.cwd.path("tools/ldx")).expect("folder");
    for module in ["sort", "count", "tolerance", "bytes", "lines"] {
        for file in [format!("{module}.ldx"), format!("{module}_main.ldx")] {
            sandbox.cwd.write(&file, "this is not Logicodex (\n");
            sandbox
                .cwd
                .write(&format!("tools/ldx/{file}"), "this is not Logicodex (\n");
        }
    }
    sandbox
        .cwd
        .write("logicodex.toml", "this is not a manifest [\n");
    sandbox.cwd.write("f", "b\na\nb\n");
    let wrong = sandbox.cwd.path("no-std");
    for std_root in [None, Some(&wrong), Some(&sandbox.cwd.0)] {
        let mut command = sandbox.command(&["tool", "count", "f"]);
        if let Some(root) = std_root {
            command.env("LOGICODEX_STD", root);
        }
        quiet(&finish(command, ""), 0, "2 b\n1 a\n", "decoys");
    }
}

/// The written sources are the repository files, byte for byte. `lines.ldx` is
/// a private dependency and is not listed here.
#[test]
fn the_embedded_sources_are_the_repository_files() {
    for name in TOOLS {
        let fake = Fake::new();
        let seen = Dir::new();
        let sources = seen.0.to_str().expect("utf-8 path");
        quiet(
            &fake.run(&["tool", name, "f"], &[("FAKE_SOURCES", sources)]),
            0,
            "",
            name,
        );
        let written: Vec<String> = seen.entries().iter().map(|f| seen.read(f)).collect();
        for file in [format!("{name}.ldx"), format!("{name}_main.ldx")] {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tools/ldx")
                .join(&file);
            let repository = std::fs::read_to_string(path).expect("tool source");
            assert!(
                written.contains(&repository),
                "{file} was not written as is"
            );
        }
    }
}

// ---- Arguments ----

#[test]
fn all_words_after_the_name_reach_the_program_one_per_line() {
    let cases: [&[&str]; 6] = [
        &["a b.txt"],
        &["-5"],
        &["--lang", "ms"],
        &["f", "-10", "-5"],
        &["--", "--"],
        &["f", "", " x "],
    ];
    for args in cases {
        let fake = Fake::new();
        let line: Vec<&str> = ["--lang", "en", "tool", "tolerance"]
            .iter()
            .chain(args)
            .copied()
            .collect();
        quiet(&fake.run(&line, &[]), 0, "", "arguments");
        let expected: String = args.iter().map(|a| format!("{a}\n")).collect();
        assert_eq!(fake.program_stdin(), expected, "{args:?}");
        let cwd = format!("cwd={}\n", fake.sandbox.cwd.0.display());
        assert!(fake.report().contains(&cwd), "{}", fake.report());
    }
}

#[test]
fn an_argument_with_a_line_end_is_exit_2_before_the_build() {
    for bad in ["a\nb", "a\n", "\n", "a\r\n", "a\r"] {
        for args in [&[bad][..], &["f", bad]] {
            let fake = Fake::new();
            let line: Vec<&str> = ["tool", "sort"].iter().chain(args).copied().collect();
            stops(&fake.run(&line, &[]), 2, &format!("{args:?}"));
            assert!(fake.builds().is_empty(), "{args:?}: built");
            fake.sandbox.assert_clean("line end");
        }
    }
}

#[test]
fn a_too_long_argument_is_exit_2_before_the_build() {
    let limit = |n: usize| "a".repeat(n);
    // Multi-byte text: the limit counts bytes.
    let wide = "é".repeat(33);
    let accepted: [&[&str]; 3] = [
        &["sort", &limit(4096)],
        &["sort", "f", &limit(64)],
        &["tolerance", "f", &limit(64), &limit(64)],
    ];
    let rejected: [&[&str]; 7] = [
        &["sort", &limit(4097)],
        &["sort", &limit(100_000)],
        &["sort", "f", &limit(65)],
        &["sort", "f", &wide],
        &["tolerance", "f", &limit(65), "1"],
        &["tolerance", "f", "1", &limit(65)],
        &["bytes", &limit(4097)],
    ];
    for args in accepted {
        let fake = Fake::new();
        let line: Vec<&str> = ["tool"].iter().chain(args).copied().collect();
        quiet(&fake.run(&line, &[]), 0, "", "at the limit");
        let expected: String = args[1..].iter().map(|a| format!("{a}\n")).collect();
        assert_eq!(fake.program_stdin(), expected);
    }
    for args in rejected {
        let fake = Fake::new();
        let line: Vec<&str> = ["tool"].iter().chain(args).copied().collect();
        stops(&fake.run(&line, &[]), 2, "over the limit");
        assert!(fake.builds().is_empty(), "built");
    }
}

// ---- The wrapper: exit codes, streams, signals ----

#[test]
fn program_output_and_exit_codes_0_to_7_pass_unchanged_and_the_build_is_silent() {
    for code in 0..8 {
        let fake = Fake::new();
        let exit = code.to_string();
        let ran = fake.run(
            &["tool", "bytes", "f"],
            &[
                ("FAKE_LINK", "noisy"),
                ("FAKE_EXIT", &exit),
                ("FAKE_OUT", "out 1\nout 2"),
                ("FAKE_ERR", "err 1\n"),
            ],
        );
        done(&ran, code, "out 1\nout 2", "passed on");
        assert_eq!(ran.err, "err 1\n", "exit {code}: {ran:?}");
        fake.sandbox.assert_clean("exit code");
    }
}

#[test]
fn a_program_ended_by_a_signal_returns_128_plus_the_signal() {
    // INT, KILL, SEGV, TERM
    for signal in [2, 9, 11, 15] {
        let fake = Fake::new();
        let number = signal.to_string();
        let ran = fake.run(
            &["tool", "bytes", "f"],
            &[("FAKE_SIGNAL", &number), ("FAKE_OUT", "before\n")],
        );
        done(&ran, 128 + signal, "before\n", "signal");
        fake.sandbox.assert_clean("signal");
    }
}

#[test]
fn a_missing_linker_is_exit_8_with_one_clear_message() {
    let sandbox = Sandbox::new();
    let linker = sandbox.cwd.path("no-such-linker");
    let mut command = sandbox.command(&["tool", "sort", "f"]);
    command.env("LOGICODEX_LINKER", &linker);
    let ran = finish(command, "");
    stops(&ran, 8, "missing linker");
    assert!(
        ran.err.contains("no-such-linker"),
        "names the linker: {ran:?}"
    );
    assert!(ran.err.to_lowercase().contains("linker"), "{ran:?}");
    assert!(
        !ran.err.to_lowercase().contains("internal compiler error"),
        "{ran:?}"
    );
    sandbox.assert_clean("missing linker");
}

#[test]
fn a_failed_build_is_exit_8_and_shows_the_linker_diagnostics() {
    let fake = Fake::new();
    let ran = fake.run(&["tool", "sort", "f"], &[("FAKE_LINK", "fail")]);
    stops(&ran, 8, "linker failed");
    assert!(
        ran.err.contains("FAKE-LINK-OUT") && ran.err.contains("FAKE-LINK-ERR"),
        "{ran:?}"
    );
    assert_eq!(fake.builds().len(), 1);
    assert!(fake.report().is_empty(), "nothing may run");
    fake.sandbox.assert_clean("build error");
}

#[test]
fn a_program_that_cannot_start_is_exit_8() {
    for kind in ["nothing", "noexec", "badinterp"] {
        let fake = Fake::new();
        let ran = fake.run(&["tool", "sort", "f"], &[("FAKE_LINK", kind)]);
        stops(&ran, 8, kind);
        fake.sandbox.assert_clean(kind);
    }
}

#[test]
fn a_temporary_folder_that_cannot_be_made_is_exit_8() {
    let base = Dir::new();
    base.write("a-file", "");
    std::fs::create_dir(base.path("read-only")).expect("folder");
    std::fs::set_permissions(
        base.path("read-only"),
        std::fs::Permissions::from_mode(0o500),
    )
    .expect("chmod");
    let mut roots = vec![base.path("a-file"), base.path("absent")];
    // Root can write into a mode 0500 folder.
    if std::fs::write(base.path("read-only/probe"), "").is_err() {
        roots.push(base.path("read-only"));
    }
    for root in roots {
        let fake = Fake::new();
        let mut command = fake.command(&["tool", "sort", "f"], &[]);
        command.env("TMPDIR", &root);
        stops(&finish(command, ""), 8, &format!("{}", root.display()));
        assert!(fake.builds().is_empty(), "built without a folder");
    }
}

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
#[test]
fn an_unsupported_host_is_exit_8() {
    let sandbox = Sandbox::new();
    sandbox.cwd.write("f", "1\n");
    stops(&sandbox.run(&["tool", "sort", "f"]), 8, "unsupported host");
    sandbox.assert_clean("unsupported host");
}

// ---- The temporary folder ----

#[test]
fn the_folder_is_private_new_and_under_tmpdir() {
    let fake = Fake::new();
    fake.sandbox.tmp.write("someone-else", "kept");
    let mut pids = Vec::new();
    for umask in ["000", "022", "077"] {
        let inner = fake.command(&["tool", "sort", "f"], &[]);
        let mut shell = Command::new("sh");
        shell
            .args(["-c", &format!("umask {umask}; exec \"$0\" \"$@\"")])
            .arg(inner.get_program())
            .args(inner.get_args())
            .current_dir(&fake.sandbox.cwd.0);
        for (key, value) in inner.get_envs() {
            match value {
                Some(value) => shell.env(key, value),
                None => shell.env_remove(key),
            };
        }
        let ran = finish(shell, "");
        quiet(&ran, 0, "", umask);
        pids.push(ran.pid.to_string());
    }
    let builds = fake.builds();
    assert_eq!(builds.len(), 3);
    let mut folders = std::collections::BTreeSet::new();
    for ((mode, folder), pid) in builds.iter().zip(&pids) {
        assert_eq!(mode, "700", "{}", folder.display());
        assert_eq!(folder.parent(), Some(fake.sandbox.tmp.0.as_path()));
        let name = folder.file_name().expect("name").to_string_lossy();
        assert!(
            !name
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|t| t == pid),
            "the name can be predicted from the process id: {name}"
        );
        assert!(folders.insert(folder.clone()), "a folder was used twice");
    }
    assert_eq!(fake.sandbox.tmp.entries(), ["someone-else"]);
}

#[test]
fn the_folder_is_gone_before_the_program_gets_its_arguments() {
    let fake = Fake::new();
    quiet(&fake.run(&["tool", "sort", "f"], &[]), 0, "", "run");
    assert!(
        fake.report().starts_with("folder=0\n"),
        "the folder was there while the program ran: {}",
        fake.report()
    );
}

#[test]
fn a_folder_that_cannot_be_removed_at_once_is_removed_after_the_program() {
    let probe = Dir::new();
    std::fs::set_permissions(&probe.0, std::fs::Permissions::from_mode(0o500)).expect("chmod");
    if std::fs::write(probe.path("probe"), "").is_ok() {
        return; // root: the removal cannot be made to fail
    }
    let fake = Fake::new();
    let ran = fake.run(
        &["tool", "sort", "f"],
        &[("FAKE_LINK", "locked"), ("FAKE_EXIT", "7")],
    );
    done(&ran, 7, "", "the result is not changed");
    assert!(fake.report().starts_with("folder=1\n"), "{}", fake.report());
    fake.sandbox.assert_clean("removed after the program");
}

/// The documented limitation: a kill during the build may leave the folder. What
/// is left is one private folder, and the next call does not touch or reuse it.
#[test]
fn a_kill_during_the_build_leaves_at_most_one_private_folder() {
    let fake = Fake::new();
    let held = fake.notes.path("held");
    let release = fake.notes.path("release");
    let mut command = fake.command(&["tool", "sort", "f"], &[("FAKE_LINK", "hang")]);
    let mut child = command
        .env("FAKE_HELD", &held)
        .env("FAKE_RELEASE", &release)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let start = Instant::now();
    while !held.exists() {
        let ended = child.try_wait().expect("wait");
        assert!(ended.is_none(), "ended before the link: {ended:?}");
        assert!(start.elapsed() < TIME_LIMIT, "the link did not start");
        std::thread::sleep(Duration::from_millis(5));
    }
    child.kill().expect("kill");
    child.wait().expect("wait");
    std::fs::write(&release, "").expect("release the linker");
    let left = fake.sandbox.tmp.entries();
    assert!(left.len() <= 1, "{left:?}");
    for name in &left {
        let mode = std::fs::metadata(fake.sandbox.tmp.path(name))
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700, "{name}");
    }
    quiet(&fake.run(&["tool", "sort", "f"], &[]), 0, "", "next call");
    assert_eq!(fake.sandbox.tmp.entries(), left);
}

#[test]
fn concurrent_calls_do_not_disturb_each_other() {
    let shared = Sandbox::new();
    std::thread::scope(|scope| {
        let calls: Vec<_> = (0..8)
            .map(|i| {
                let shared = &shared;
                scope.spawn(move || {
                    let file = format!("f{i}");
                    shared.cwd.write(&file, format!("{i}\n{i}\n"));
                    let ran = shared.run(&["tool", "count", &file]);
                    quiet(&ran, 0, &format!("2 {i}\n"), &file);
                })
            })
            .collect();
        for call in calls {
            call.join().expect("call");
        }
    });
    shared.assert_clean("concurrent real calls");

    let fake = Fake::new();
    std::thread::scope(|scope| {
        for i in 0..8 {
            let fake = &fake;
            scope.spawn(move || {
                let file = format!("f{i}");
                let report = fake.notes.path(&format!("report{i}"));
                let mut command = fake.command(&["tool", "count", &file], &[]);
                command.env("FAKE_REPORT", &report);
                quiet(&finish(command, ""), 0, "", &file);
                let report = std::fs::read_to_string(report).expect("report");
                assert!(report.ends_with(&format!("stdin={file}\n")), "{report}");
            });
        }
    });
    let folders: std::collections::BTreeSet<PathBuf> =
        fake.builds().into_iter().map(|(_, dir)| dir).collect();
    assert_eq!(folders.len(), 8, "each call has its own folder");
    fake.sandbox.assert_clean("concurrent calls");
}

#[test]
fn tool_list_shows_the_limits_and_exit_codes_0_to_8() {
    for lang in ["en", "ms"] {
        let ran = ran_tool(&["--lang", lang, "tool", "list"]);
        for limit in [4096, 64, 10_000, 1000] {
            assert!(has_number(&ran.out, limit), "{lang}: {limit}\n{}", ran.out);
        }
        for code in 0..9 {
            assert!(
                ran.out
                    .lines()
                    .any(|l| first_word(l) == code.to_string().as_str()),
                "{lang}: no line for exit {code}\n{}",
                ran.out
            );
        }
    }
}
