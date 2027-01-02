//! CLI-1 (`OD-CLI-01`): `--quiet`, `--timings`, `check --profile`, and `--secure`
//! without its false hash. Every case runs the real program.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

const GOOD: &str = "print 7;\n";
const ACTOR: &str = "actor w(n: I64) begin\n    print n;\nend\nspawn w(5);\njoin w;\n";
const SERVICE: &str =
    "service web { port: 8080, requires: Net.Admin, handler: h, policy: Block }\n";

struct Folder(PathBuf);

impl Folder {
    fn new(source: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ldx_cli1_{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test folder");
        std::fs::write(dir.join("main.ldx"), source).expect("write source");
        Self(dir)
    }

    fn files(&self) -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<_> = std::fs::read_dir(&self.0)
            .expect("list folder")
            .map(|entry| entry.expect("entry").path())
            .map(|path| {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                (name, std::fs::read(&path).expect("read file"))
            })
            .collect();
        files.sort();
        files
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, PartialEq)]
struct Seen {
    out: String,
    err: String,
    code: Option<i32>,
}

fn run_in(dir: &Path, arguments: &[&str], linker: Option<&str>) -> Seen {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
    command.current_dir(dir).args(arguments);
    command.env_remove("LOGICODEX_LANG");
    command.env_remove("LOGICODEX_LINKER");
    if let Some(linker) = linker {
        command.env("LOGICODEX_LINKER", linker);
    }
    let output = command.output().expect("run compiler");
    Seen {
        out: String::from_utf8(output.stdout).expect("UTF-8"),
        err: String::from_utf8(output.stderr).expect("UTF-8"),
        code: output.status.code(),
    }
}

fn run(source: &str, arguments: &[&str]) -> Seen {
    run_in(&Folder::new(source).0, arguments, None)
}

fn with<'a>(arguments: &[&'a str], more: &[&'a str]) -> Vec<&'a str> {
    [arguments, more].concat()
}

/// Every form of a build, and its status lines, which no option changes.
const BUILDS: [(&[&str], &str); 7] = [
    (
        &["compile", "main.ldx"],
        "Native executable written to main\n",
    ),
    (
        &["compile", "main.ldx", "--no-optimize"],
        "Native executable written to main\n",
    ),
    (
        &["compile", "main.ldx", "--object-only"],
        "Object file written to main.o\n",
    ),
    (
        &["compile", "main.ldx", "--emit-ir"],
        "LLVM IR written to main.ll\nNative executable written to main\n",
    ),
    (
        &["compile", "main.ldx", "--target", "freestanding"],
        "Freestanding object written to main.o\nFreestanding target plan written to \
         main.freestanding.md (arch: X86_64, triple: x86_64-unknown-none)\n",
    ),
    (
        &["compile", "main.ldx", "--target", "wasm"],
        "WASM module written to main.o\n  Triple: wasm32-unknown-unknown\n  \
         Use: wasm-ld --no-entry -o output.wasm main.o --export-all\n",
    ),
    (
        &["compile", "main.ldx", "--secure"],
        "Native executable written to main\nSecurity plan written to main.security.md; \
         it is only a plan, no integrity check is done\n",
    ),
];

#[test]
fn quiet_removes_the_status_lines_and_nothing_else() {
    for (arguments, lines) in BUILDS {
        let plain = Folder::new(GOOD);
        let seen = run_in(&plain.0, arguments, None);
        assert_eq!((seen.out.as_str(), seen.err.as_str()), (lines, ""));
        assert_eq!(seen.code, Some(0));
        for more in [&["--quiet"][..], &["-q"], &["-q", "--timings"]] {
            let quiet = Folder::new(GOOD);
            let seen = run_in(&quiet.0, &with(arguments, more), None);
            assert_eq!((seen.out.as_str(), seen.code), ("", Some(0)));
            assert_eq!(seen.err.is_empty(), more.len() == 1, "{}", seen.err);
            assert!(quiet.files() == plain.files(), "{arguments:?} {more:?}");
        }
        if plain.0.join("main").exists() {
            let ran = Command::new(plain.0.join("main")).output().expect("run");
            assert_eq!(ran.stdout, b"7\n");
        }
    }
    let seen = run(GOOD, &["check", "main.ldx"]);
    assert_eq!(seen.out, "main.ldx: semantic validation succeeded\n");
    assert_eq!((seen.err.as_str(), seen.code), ("", Some(0)));
    let seen = run(GOOD, &["check", "main.ldx", "-q"]);
    assert_eq!((seen.out.as_str(), seen.err.as_str()), ("", ""));
    assert_eq!(seen.code, Some(0));
}

#[test]
fn quiet_keeps_every_error() {
    for (source, arguments, linker) in [
        ("print x;\n", &["compile", "main.ldx"][..], None),
        ("print x;\n", &["check", "main.ldx"], None),
        ("let = 1;\n", &["check", "main.ldx"], None),
        (GOOD, &["compile", "absent.ldx"], None),
        (GOOD, &["check", "absent.ldx"], None),
        (GOOD, &["check", "main.ldx", "--dict", "main.ldx"], None),
        (GOOD, &["compile", "main.ldx", "--grant", "moon"], None),
        (GOOD, &["compile", "main.ldx"], Some("false")),
        (GOOD, &["compile", "main.ldx"], Some("/no/such/linker")),
    ] {
        let folder = Folder::new(source);
        let plain = run_in(&folder.0, arguments, linker);
        assert_eq!(plain.code, Some(1), "{plain:?}");
        assert!(!plain.err.is_empty() && plain.out.is_empty(), "{plain:?}");
        let quiet = run_in(&folder.0, &with(arguments, &["--quiet"]), linker);
        assert_eq!(plain, quiet);
    }
}

#[test]
fn quiet_keeps_a_warning_and_the_output_of_the_linker() {
    let plain = run(SERVICE, &["check", "main.ldx"]);
    let quiet = run(SERVICE, &["check", "main.ldx", "-q"]);
    let warning = "not in the standard capability vocabulary";
    assert!(plain.err.contains(warning), "{plain:?}");
    assert_eq!((quiet.out.as_str(), quiet.code), ("", Some(0)));
    assert_eq!(plain.err, quiet.err);

    // `echo` prints its arguments and succeeds.
    let folder = Folder::new(GOOD);
    let seen = run_in(&folder.0, &["compile", "main.ldx", "-q"], Some("echo"));
    assert!(seen.out.starts_with("main.o "), "{seen:?}");
    assert_eq!(seen.out.lines().count(), 1, "{seen:?}");
}

/// The heading, the steps with their time in tenths, and the name of a failed step.
fn block(err: &str) -> (String, Vec<(String, u64)>, Option<String>) {
    let mut lines = err.lines();
    let heading = lines.next().expect("heading").to_string();
    let mut steps = Vec::new();
    let mut failed = None;
    for line in lines.take_while(|line| line.starts_with("  ")) {
        let (before, after) = line.split_once(" ms").expect("a time");
        let (name, time) = before.trim().rsplit_once(' ').expect("a name");
        let (whole, tenth) = time.split_once('.').expect("one decimal");
        assert_eq!(tenth.len(), 1, "{line}");
        let name = name.trim().to_string();
        if !after.is_empty() {
            assert_eq!(after, "  failed", "{line}");
            assert_eq!(failed.replace(name.clone()), None, "{err}");
        }
        let tenths = format!("{whole}{tenth}").parse().expect("a number");
        steps.push((name, tenths));
    }
    (heading, steps, failed)
}

#[test]
fn timings_show_the_steps_that_ran() {
    let native = "native x86_64-unknown-linux-gnu";
    let bare_metal = "freestanding x86_64-unknown-none";
    let wasm = "wasm wasm32-unknown-unknown";
    let collides = "function memcpy(a: I64) -> I64 begin return a; end\nprint memcpy(7);\n";
    for (source, arguments, linker, heading, steps, failed) in [
        (
            GOOD,
            &["compile", "main.ldx"][..],
            None,
            format!("{native}, profile std, optimized"),
            "front end,code,optimize,link,total",
            None,
        ),
        (
            GOOD,
            &["compile", "main.ldx", "--no-optimize", "--profile", "bare"],
            None,
            format!("{native}, profile bare, not optimized"),
            "front end,code,link,total",
            None,
        ),
        (
            GOOD,
            &["compile", "main.ldx", "--object-only"],
            None,
            format!("{native}, profile std, optimized"),
            "front end,code,optimize,total",
            None,
        ),
        (
            collides,
            &["compile", "main.ldx", "--object-only"],
            None,
            format!("{native}, profile std, not optimized"),
            "front end,code,total",
            None,
        ),
        (
            GOOD,
            &["compile", "main.ldx", "--target", "freestanding"],
            None,
            format!("{bare_metal}, profile std, optimized"),
            "front end,code,optimize,total",
            None,
        ),
        (
            GOOD,
            &["compile", "main.ldx", "--target", "wasm"],
            None,
            format!("{wasm}, profile std, not optimized"),
            "front end,code,total",
            None,
        ),
        (
            GOOD,
            &["check", "main.ldx"],
            None,
            native.to_string(),
            "front end,total",
            None,
        ),
        (
            ACTOR,
            &["check", "main.ldx", "--profile", "actor"],
            None,
            format!("{native}, profile actor"),
            "front end,total",
            None,
        ),
        (
            "print x;\n",
            &["compile", "main.ldx"],
            None,
            format!("{native}, profile std"),
            "front end,total",
            Some("front end"),
        ),
        (
            "print x;\n",
            &["check", "main.ldx"],
            None,
            native.to_string(),
            "front end,total",
            Some("front end"),
        ),
        (
            GOOD,
            &["compile", "main.ldx"],
            Some("false"),
            format!("{native}, profile std, optimized"),
            "front end,code,optimize,link,total",
            Some("link"),
        ),
        (
            GOOD,
            &["compile", "main.ldx", "-o", "no/folder"],
            None,
            format!("{native}, profile std"),
            "front end,code,total",
            Some("code"),
        ),
    ] {
        let folder = Folder::new(source);
        let plain = run_in(&folder.0, arguments, linker);
        let seen = run_in(&folder.0, &with(arguments, &["--timings"]), linker);
        assert_eq!((&seen.out, seen.code), (&plain.out, plain.code));
        // The error follows the block and is the same as without the option.
        assert!(seen.err.ends_with(&plain.err), "{}", seen.err);
        let (found_heading, found, found_failed) = block(&seen.err);
        assert_eq!(found_heading, heading, "{}", seen.err);
        let names: Vec<&str> = found.iter().map(|step| step.0.as_str()).collect();
        assert_eq!(names.join(","), steps, "{}", seen.err);
        assert_eq!(found_failed.as_deref(), failed, "{}", seen.err);
        let (total, parts) = found.split_last().expect("total");
        let sum: u64 = parts.iter().map(|step| step.1).sum();
        assert!(sum <= total.1 + parts.len() as u64, "{}", seen.err);
    }
}

#[test]
fn every_text_has_both_languages() {
    let arguments = |language| ["compile", "main.ldx", "-q", "--timings", "--lang", language];
    let seen = run(GOOD, &arguments("ms")).err;
    for text in [
        "profil std, dioptimumkan",
        "  analisis ",
        "  penjanaan kod ",
        "  pengoptimuman ",
        "  pautan ",
        "  jumlah ",
    ] {
        assert!(seen.contains(text), "{text}\n{seen}");
    }
    let both = run(GOOD, &arguments("both")).err;
    assert!(both.contains("profil std / profile std, dioptimumkan / optimized"));
    assert!(both.contains("  analisis / front end "), "{both}");
    let plain = with(&arguments("ms"), &["--no-optimize"]);
    assert!(run(GOOD, &plain).err.contains("tidak dioptimumkan"));
    assert!(run("print x;\n", &arguments("ms"))
        .err
        .contains("ms  gagal\n"));
    let seen = run(GOOD, &["compile", "main.ldx", "--secure", "--lang", "ms"]).out;
    let text = "Pelan keselamatan ditulis ke main.security.md; ini hanya pelan, tiada semakan \
                integriti dibuat\n";
    assert!(seen.ends_with(text), "{seen}");
}

#[test]
fn check_with_a_profile_gives_the_answer_of_compile() {
    for (source, profile, accepted) in [
        (GOOD, "bare", true),
        (GOOD, "std", true),
        (GOOD, "safe", false),
        (GOOD, "service", false),
        (ACTOR, "bare", false),
        (ACTOR, "std", false),
        (ACTOR, "actor", true),
        (SERVICE, "std", false),
        (SERVICE, "actor", false),
    ] {
        let check = run(source, &["check", "main.ldx", "--profile", profile]);
        let compile = run(source, &["compile", "main.ldx", "--profile", profile]);
        assert_eq!(check.code == Some(0), accepted, "{profile} {check:?}");
        assert_eq!(check.code, compile.code, "{profile} {compile:?}");
        // `check` also warns about the capability of a service.
        assert!(check.err.ends_with(&compile.err), "{check:?} {compile:?}");
        assert_eq!(compile.err.is_empty(), accepted, "{compile:?}");
        // Without the option the profile is no subject of `check`.
        assert_eq!(run(source, &["check", "main.ldx"]).code, Some(0));
    }
    // A profile that is fine changes no error of the source.
    let source = format!("{ACTOR}print x;\n");
    let plain = run(&source, &["check", "main.ldx"]);
    let actor = run(&source, &["check", "main.ldx", "--profile", "actor"]);
    assert_eq!(plain, actor);
}

#[test]
fn the_security_plan_claims_no_check() {
    let folder = Folder::new(GOOD);
    let seen = run_in(&folder.0, &["compile", "main.ldx", "-s"], None);
    let plan = std::fs::read_to_string(folder.0.join("main.security.md")).expect("plan");
    assert!(plan.contains("No integrity check is done. This file is a plan."));
    for word in [
        "Module hash",
        "module hash",
        "known-good",
        "Verification",
        "mismatch",
    ] {
        assert!(!plan.contains(word) && !seen.out.contains(word), "{word}");
    }
}
