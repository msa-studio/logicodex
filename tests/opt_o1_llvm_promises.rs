//! OPT-1 card O1: guard for the LLVM promises the source builder writes.
//!
//! The fenced manifest in `docs/architecture/llvm-promises.md` (section 8) lists
//! each written promise by class and file. `scan_promises` counts the same tokens
//! in `src/codegen.rs` and `src/codegen/**` (without `tests.rs`). The guard fails
//! both ways: a site with no manifest entry, and an entry with no site.
//!
//! The probe tests run each source-defined program as built, and through the
//! pinned `opt -passes='default<O2>'` and `llc`, and compare output and exit code.
//! The pinned tools come only from `LLVM_SYS_231_PREFIX`; there is no `PATH`
//! fallback and a missing tool fails the test. The `opt` use is for tests only.
//!
//! Note (table section 3): the printed `.ll` is written after the backend ran, so it
//! already has `nsw`/`nuw`/`align`. The O2 runs feed that printed module to `opt`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// `(class, file)` -> count.
type Counts = BTreeMap<(String, String), usize>;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Parse the first fenced `text` block after the section 8 heading.
fn parse_manifest(doc: &str) -> Counts {
    let section = doc
        .split("\n## 8.")
        .nth(1)
        .expect("llvm-promises.md has no section 8");
    let block = section
        .split("```text\n")
        .nth(1)
        .and_then(|rest| rest.split("\n```").next())
        .expect("section 8 has no fenced manifest block");
    let mut counts = Counts::new();
    for line in block
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
    {
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        assert!(cols.len() == 4, "bad manifest line: {line}");
        let count: usize = cols[2].parse().expect("manifest count");
        counts.insert((cols[0].to_string(), cols[1].to_string()), count);
    }
    counts
}

/// `(class, tokens)`: a line holding any of the tokens counts once per token.
const CLASSES: &[(&str, &[&str])] = &[
    ("inbounds", &["build_in_bounds_gep"]),
    ("unreachable", &["build_unreachable"]),
    ("attr_create", &["create_enum_attribute"]),
    ("attr_add", &["add_attribute"]),
    ("const_global", &["set_constant"]),
    ("add_global", &["add_global"]),
    ("volatile", &["set_volatile"]),
    ("inline_asm", &["create_inline_asm"]),
    ("int_to_ptr", &["build_int_to_ptr"]),
    ("ptr_to_int", &["build_ptr_to_int"]),
    ("div", &["build_int_signed_div", "build_int_unsigned_div"]),
    ("rem", &["build_int_signed_rem", "build_int_unsigned_rem"]),
    ("shift", &["build_left_shift", "build_right_shift"]),
    ("float_to_int", &["llvm.fptosi.sat", "llvm.fptoui.sat"]),
    ("nobuiltin", &["nobuiltin"]),
    ("struct_gep", &["build_struct_gep"]),
    ("set_alignment", &["set_alignment"]),
    ("target_facts", &["set_module_target_facts(clone,"]),
];

/// Tokens that must not appear at all until a table row exists (manifest `zero_sites`).
const ZERO_SITES: &[&str] = &[
    "build_memcpy",
    "build_memmove",
    "build_memset",
    "nsw",
    "nuw",
    "exact",
    "mustprogress",
    "willreturn",
    "noalias",
    "nonnull",
    "noundef",
    "dereferenceable",
    "fast_math",
    "build_gep",
    "set_data_layout",
    "set_triple",
];

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// True when `token` occurs in `line` and is not inside a longer alphanumeric word.
/// `_` and `.` count as separators, so `build_int_nsw_add` holds `nsw`.
fn has_token(line: &str, token: &str) -> bool {
    line.match_indices(token).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + token.len()..].chars().next();
        !before.is_some_and(is_word) && !after.is_some_and(is_word)
    })
}

/// The line without the text between double quotes.
fn strip_strings(line: &str) -> String {
    line.split('"').step_by(2).collect()
}

fn codegen_files(root: &Path) -> Vec<(String, PathBuf)> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) {
        let mut entries: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap()).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel_name = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if entry.file_type().unwrap().is_dir() {
                walk(&entry.path(), &rel_name, out);
            } else if name.ends_with(".rs") && name != "tests.rs" {
                out.push((rel_name, entry.path()));
            }
        }
    }
    let mut files = vec![("codegen.rs".to_string(), root.join("src/codegen.rs"))];
    walk(&root.join("src/codegen"), "", &mut files);
    files
}

/// Count the written promises under `root` (`src/codegen.rs`, `src/codegen/**`).
/// Comment lines are skipped. `zero_sites` is one row: `(all files)`.
fn scan_promises(root: &Path) -> Counts {
    let mut counts = Counts::new();
    for (file, path) in codegen_files(root) {
        let text = fs::read_to_string(&path).unwrap();
        for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
            for (class, tokens) in CLASSES {
                for token in *tokens {
                    if has_token(line, token) {
                        *counts.entry((class.to_string(), file.clone())).or_default() += 1;
                    }
                }
            }
            // Zero-site tokens are builder calls and flags, not prose in a message.
            let code = strip_strings(line);
            for token in ZERO_SITES {
                if has_token(&code, token) {
                    *counts
                        .entry(("zero_sites".to_string(), "(all files)".to_string()))
                        .or_default() += 1;
                }
            }
        }
    }
    counts
}

/// Differences between manifest and scan; empty means equal.
fn compare(manifest: &Counts, scan: &Counts) -> Vec<String> {
    let mut out = Vec::new();
    let keys: std::collections::BTreeSet<_> = manifest.keys().chain(scan.keys()).collect();
    for key in keys {
        let want = manifest.get(key).copied();
        let got = scan.get(key).copied();
        // `zero_sites` with no scan entry means zero, which is the manifest value.
        if key.0 == "zero_sites" && want == Some(0) && got.is_none() {
            continue;
        }
        if want != got {
            out.push(format!(
                "{} | {}: manifest {:?}, source {:?}",
                key.0, key.1, want, got
            ));
        }
    }
    out
}

fn manifest() -> Counts {
    let doc = fs::read_to_string(repo_root().join("docs/architecture/llvm-promises.md"))
        .expect("read llvm-promises.md");
    parse_manifest(&doc)
}

#[test]
fn guard_live_tree_matches_manifest() {
    let diffs = compare(&manifest(), &scan_promises(&repo_root()));
    assert!(
        diffs.is_empty(),
        "promise guard: add a table row and a manifest entry, or remove the promise:\n{}",
        diffs.join("\n")
    );
}

#[test]
fn guard_self_test_red_then_green() {
    let tmp = std::env::temp_dir().join(format!("o1-guard-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("src")).unwrap();
    fs::copy(
        repo_root().join("src/codegen.rs"),
        tmp.join("src/codegen.rs"),
    )
    .unwrap();
    copy_dir(&repo_root().join("src/codegen"), &tmp.join("src/codegen"));

    // GREEN: an untouched copy matches.
    let green = compare(&manifest(), &scan_promises(&tmp));
    assert!(
        green.is_empty(),
        "pristine copy must match:\n{}",
        green.join("\n")
    );

    // RED: one injected build_in_bounds_gep in text.rs is an unlisted promise.
    let text = tmp.join("src/codegen/text.rs");
    let mut src = fs::read_to_string(&text).unwrap();
    src.push_str("\nfn injected_promise() { let _ = b.build_in_bounds_gep(t, p, &[], \"x\"); }\n");
    fs::write(&text, src).unwrap();
    let red = compare(&manifest(), &scan_promises(&tmp));
    let _ = fs::remove_dir_all(&tmp);
    assert!(
        red.iter().any(|d| d.starts_with("inbounds | text.rs")),
        "injected build_in_bounds_gep must be reported, got: {red:?}"
    );
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

// ---------------------------------------------------------------------------
// Probes: as built versus pinned `opt -passes='default<O2>'` + `llc`
// ---------------------------------------------------------------------------

/// `(name, expected exit code, class, source)`. Expected codes are source-defined:
/// 70 is the runtime failure exit (`logicodex-rt:NNNN` on stderr), other values
/// are what the program returns.
const PROBES: &[(&str, i32, &str, &str)] = &[
    (
        "p01_div_min",
        0,
        "division MIN / -1",
        r#"function div(a: I64, b: I64) -> I64 begin
    return a / b;
end
function rem(a: I64, b: I64) -> I64 begin
    return a % b;
end
function main() -> I64 begin
    let min: I64 = (0 - 9223372036854775807) - 1;
    let neg: I64 = 0 - 1;
    if div(min, neg) != min begin
        return 1;
    end
    if rem(min, neg) != 0 begin
        return 2;
    end
    let a: I8 = (0i8 - 127i8) - 1i8;
    let n8: I8 = 0i8 - 1i8;
    if a / n8 != a begin
        return 3;
    end
    return 0;
end
"#,
    ),
    (
        "p02_div_zero",
        70,
        "division by zero",
        r#"function div(a: I64, b: I64) -> I64 begin
    return a / b;
end
function main() -> I64 begin
    let z: I64 = 0;
    return div(7, z);
end
"#,
    ),
    (
        "p03_shifts",
        0,
        "shifts at and past the width",
        r#"function shl(a: I64, n: I64) -> I64 begin
    return a << n;
end
function shr(a: I64, n: I64) -> I64 begin
    return a >> n;
end
function main() -> I64 begin
    if shl(1, 63) >= 0 begin
        return 1;
    end
    if shl(1, 64) != 0 begin
        return 2;
    end
    if shr(256, 64) != 0 begin
        return 3;
    end
    if shr(0 - 8, 70) != (0 - 1) begin
        return 4;
    end
    let b: U8 = 255u8;
    let k: U8 = 8u8;
    if (b << k) != 0u8 begin
        return 5;
    end
    return 0;
end
"#,
    ),
    (
        "p04_shift_neg",
        70,
        "negative shift amount",
        r#"function shl(a: I64, n: I64) -> I64 begin
    return a << n;
end
function main() -> I64 begin
    let n: I64 = 0 - 1;
    return shl(1, n);
end
"#,
    ),
    (
        "p05_float_int",
        0,
        "float to integer",
        r#"function f(x: F64) -> I64 begin
    return x as I64;
end
function u(x: F64) -> U8 begin
    return x as U8;
end
function main() -> I64 begin
    let big: F64 = 1000000.0 * 1000000.0 * 1000000.0 * 1000000.0;
    let zero: F64 = 0.0;
    let nan: F64 = zero / zero;
    if f(big) != 9223372036854775807 begin
        return 1;
    end
    if f(nan) != 0 begin
        return 2;
    end
    if u(256.0) != 255u8 begin
        return 3;
    end
    if u(0.0 - 5.0) != 0u8 begin
        return 4;
    end
    return 0;
end
"#,
    ),
    (
        "p06_index_last",
        0,
        "inbounds, last index",
        r#"function get(a: [I64; 3], i: I64) -> I64 begin
    return a[i];
end
function main() -> I64 begin
    let a: [I64; 3] = [1, 2, 3];
    let last: I64 = 2;
    if get(a, last) != 3 begin
        return 1;
    end
    return 0;
end
"#,
    ),
    (
        "p07_index_len",
        70,
        "inbounds, index == len",
        r#"function get(a: [I64; 3], i: I64) -> I64 begin
    return a[i];
end
function main() -> I64 begin
    let a: [I64; 3] = [1, 2, 3];
    let n: I64 = 3;
    return get(a, n);
end
"#,
    ),
    (
        "p08_index_wide",
        70,
        "inbounds, index wider than 32 bits",
        r#"function get(a: [I64; 3], i: I64) -> I64 begin
    return a[i];
end
function main() -> I64 begin
    let a: [I64; 3] = [1, 2, 3];
    let w: I64 = 4294967296 + 1;
    return get(a, w);
end
"#,
    ),
    (
        "p09_index_neg",
        70,
        "inbounds, negative index",
        r#"function get(a: [I64; 3], i: I64) -> I64 begin
    return a[i];
end
function main() -> I64 begin
    let a: [I64; 3] = [1, 2, 3];
    let n: I64 = 0 - 1;
    return get(a, n);
end
"#,
    ),
    (
        "p10_enum_match",
        7,
        "enum tag",
        r#"enum Color begin
    Red;
    Blue;
end
function main() -> I64 begin
    let paint: Color = Color::Blue;
    if paint == Color::Blue begin
        return 7;
    end
    return 1;
end
"#,
    ),
    (
        "p11_finite_volatile_free",
        0,
        "loop without mustprogress",
        r#"function main() -> I64 begin
    let i: I64 = 0;
    while i < 1000000 begin
        i = i + 1;
    end
    return 0;
end
"#,
    ),
    (
        "p12_own_fn_names",
        0,
        "own function named like a libc function",
        r#"function memcpy(a: I64) -> I64 begin
    return a + 1;
end
function abs(a: I64) -> I64 begin
    return a + 2;
end
function main() -> I64 begin
    return memcpy(1) + abs(1) - 5;
end
"#,
    ),
];

const RUN_TIMEOUT: Duration = Duration::from_secs(20);
const TOOL_TIMEOUT: Duration = Duration::from_secs(120);

/// Path of a pinned LLVM tool. Only `LLVM_SYS_231_PREFIX` is used; there is no
/// `PATH` fallback. A missing prefix or tool fails the test.
fn pinned_tool(name: &str) -> PathBuf {
    let prefix = std::env::var("LLVM_SYS_231_PREFIX").unwrap_or_else(|_| {
        panic!("LLVM_SYS_231_PREFIX is not set: the pinned `{name}` is required, this test does not skip")
    });
    let tool = Path::new(&prefix).join("bin").join(name);
    assert!(
        tool.is_file(),
        "pinned `{name}` missing at {}: the O1 tests do not fall back to PATH",
        tool.display()
    );
    tool
}

struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Run a command with a time limit; output goes through files in `dir`.
fn run_bounded(cmd: &mut Command, dir: &Path, limit: Duration) -> Ran {
    let out = dir.join("bounded.out");
    let err = dir.join("bounded.err");
    let mut child = cmd
        .stdin(std::process::Stdio::null())
        .stdout(fs::File::create(&out).unwrap())
        .stderr(fs::File::create(&err).unwrap())
        .spawn()
        .unwrap_or_else(|e| panic!("cannot start {cmd:?}: {e}"));
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let read = |p: &Path| String::from_utf8_lossy(&fs::read(p).unwrap()).into_owned();
    let stderr = read(&err);
    assert!(
        status.is_some(),
        "timeout after {limit:?}: {cmd:?}\n{stderr}"
    );
    Ran {
        code: status.unwrap().code(),
        stdout: read(&out),
        stderr,
    }
}

fn scratch_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("o1-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// `logicodex compile <src> --emit-ir -o <dir>/<name>`: writes `<name>`, `<name>.ll`, `<name>.o`.
fn compile_emit_ir(src: &Path, out: &Path, dir: &Path) -> Ran {
    run_bounded(
        Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["compile"])
            .arg(src)
            .arg("--emit-ir")
            .arg("-o")
            .arg(out),
        dir,
        TOOL_TIMEOUT,
    )
}

fn sanitizer_text(ran: &Ran) -> bool {
    let all = format!("{}{}", ran.stdout, ran.stderr);
    all.contains("Sanitizer") || all.contains("runtime error:")
}

fn run_probe(name: &str) {
    let (_, expected, class, source) = PROBES.iter().find(|p| p.0 == name).expect("probe");
    // Tools first: a missing tool must fail before anything else runs.
    let opt = pinned_tool("opt");
    let llc = pinned_tool("llc");
    let dir = scratch_dir(name);
    let src = dir.join(format!("{name}.ldx"));
    fs::write(&src, source).unwrap();
    let exe = dir.join(name);

    let build = compile_emit_ir(&src, &exe, &dir);
    assert_eq!(
        build.code,
        Some(0),
        "{name}: compile failed:\n{}",
        build.stderr
    );

    // Baseline. A wrong result or a sanitizer report stops here; O2 is not run on it.
    let base = run_bounded(&mut Command::new(&exe), &dir, RUN_TIMEOUT);
    assert!(
        base.code == Some(*expected) && !sanitizer_text(&base),
        "BASELINE MISMATCH ({class}, {name}): exit {:?}, expected {expected}; stderr {:?}. \
         Today's build is wrong or unsafe: stop and report. O2 was NOT run.",
        base.code,
        base.stderr
    );

    // O2: pinned opt on the emitted IR, pinned llc, then the same runtime link path as the driver.
    let ll = dir.join(format!("{name}.ll"));
    let o2_ll = dir.join(format!("{name}.o2.ll"));
    let o2_obj = dir.join(format!("{name}.o2.o"));
    let o2_exe = dir.join(format!("{name}.o2"));
    let step = run_bounded(
        Command::new(&opt)
            .arg("-passes=default<O2>")
            .arg("-S")
            .arg(&ll)
            .arg("-o")
            .arg(&o2_ll),
        &dir,
        TOOL_TIMEOUT,
    );
    assert_eq!(step.code, Some(0), "{name}: opt failed:\n{}", step.stderr);
    // The native driver builds with PIC.
    let step = run_bounded(
        Command::new(&llc)
            .args(["-filetype=obj", "-relocation-model=pic"])
            .arg(&o2_ll)
            .arg("-o")
            .arg(&o2_obj),
        &dir,
        TOOL_TIMEOUT,
    );
    assert_eq!(step.code, Some(0), "{name}: llc failed:\n{}", step.stderr);
    let runtime = dir.join("runtime.s");
    fs::write(&runtime, logicodex::os::runtime_assembly()).unwrap();
    let linker = std::env::var("LOGICODEX_LINKER").unwrap_or_else(|_| "cc".to_string());
    let step = run_bounded(
        Command::new(linker)
            .arg(&o2_obj)
            .arg(&runtime)
            .arg("-o")
            .arg(&o2_exe),
        &dir,
        TOOL_TIMEOUT,
    );
    assert_eq!(step.code, Some(0), "{name}: link failed:\n{}", step.stderr);

    let o2 = run_bounded(&mut Command::new(&o2_exe), &dir, RUN_TIMEOUT);
    assert!(
        !sanitizer_text(&o2),
        "{name}: sanitizer text under O2: {}",
        o2.stderr
    );
    let same = base.code == o2.code && base.stdout == o2.stdout && base.stderr == o2.stderr;
    assert!(
        same,
        "O2 DIFFERS ({class}, {name}): as built exit {:?} out {:?} err {:?}; default<O2> exit {:?} out {:?} err {:?}",
        base.code, base.stdout, base.stderr, o2.code, o2.stdout, o2.stderr
    );
    let _ = fs::remove_dir_all(&dir);
}

macro_rules! probe_tests {
    ($($test:ident => $name:literal,)*) => {
        $(#[test] fn $test() { run_probe($name); })*
    };
}

probe_tests! {
    probe_p01_div_min => "p01_div_min",
    probe_p02_div_zero => "p02_div_zero",
    probe_p03_shifts => "p03_shifts",
    probe_p04_shift_neg => "p04_shift_neg",
    probe_p05_float_int => "p05_float_int",
    probe_p06_index_last => "p06_index_last",
    probe_p07_index_len => "p07_index_len",
    probe_p08_index_wide => "p08_index_wide",
    probe_p09_index_neg => "p09_index_neg",
    probe_p10_enum_match => "p10_enum_match",
    probe_p11_finite_volatile_free => "p11_finite_volatile_free",
    probe_p12_own_fn_names => "p12_own_fn_names",
}

#[test]
fn probe_b12_real_endless_loop_is_time_bounded() {
    let dir = scratch_dir("p11_real_endless");
    let src = dir.join("p11_real_endless.ldx");
    fs::write(
        &src,
        "function main() -> I64 begin\n    let x: I64 = 1;\n    while x == 1 begin\n    end\n    return 5;\nend\n",
    )
    .unwrap();
    let exe = dir.join("p11_real_endless");
    let build = compile_emit_ir(&src, &exe, &dir);
    assert_eq!(build.code, Some(0), "compile failed: {}", build.stderr);

    let stays_running = |program: &Path| {
        let mut child = Command::new(program)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("start endless loop");
        let started = Instant::now();
        while child.try_wait().unwrap().is_none() && started.elapsed() < Duration::from_millis(250)
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        let timed_out = child.try_wait().unwrap().is_none();
        if timed_out {
            child.kill().unwrap();
            child.wait().unwrap();
        }
        timed_out
    };
    assert!(stays_running(&exe), "baseline endless loop terminated");

    let opt = pinned_tool("opt");
    let llc = pinned_tool("llc");
    let ll = dir.join("p11_real_endless.ll");
    let o2_ll = dir.join("p11_real_endless.o2.ll");
    let o2_obj = dir.join("p11_real_endless.o2.o");
    let o2_exe = dir.join("p11_real_endless.o2");
    let step = run_bounded(
        Command::new(&opt)
            .args(["-passes=default<O2>", "-S"])
            .arg(&ll)
            .arg("-o")
            .arg(&o2_ll),
        &dir,
        TOOL_TIMEOUT,
    );
    assert_eq!(step.code, Some(0), "opt failed: {}", step.stderr);
    let step = run_bounded(
        Command::new(&llc)
            .args(["-filetype=obj", "-relocation-model=pic"])
            .arg(&o2_ll)
            .arg("-o")
            .arg(&o2_obj),
        &dir,
        TOOL_TIMEOUT,
    );
    assert_eq!(step.code, Some(0), "llc failed: {}", step.stderr);
    let runtime = dir.join("runtime.s");
    fs::write(&runtime, logicodex::os::runtime_assembly()).unwrap();
    let linker = std::env::var("LOGICODEX_LINKER").unwrap_or_else(|_| "cc".to_string());
    let step = run_bounded(
        Command::new(linker)
            .arg(&o2_obj)
            .arg(&runtime)
            .arg("-o")
            .arg(&o2_exe),
        &dir,
        TOOL_TIMEOUT,
    );
    assert_eq!(step.code, Some(0), "link failed: {}", step.stderr);
    assert!(
        stays_running(&o2_exe),
        "default<O2> endless loop terminated"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pinned_tools_are_required() {
    for tool in ["opt", "llc"] {
        let path = pinned_tool(tool);
        let dir = scratch_dir("tool");
        let ran = run_bounded(Command::new(&path).arg("--version"), &dir, TOOL_TIMEOUT);
        assert!(
            ran.stdout.contains("23.1"),
            "{tool} is not the pinned 23.1: {}",
            ran.stdout
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

// ---------------------------------------------------------------------------
// `opt -passes=verify,lint` over the examples and the probes
// ---------------------------------------------------------------------------

/// The one finding that is explained in the table (section 7, `emit_hir_stmt` `Let`).
const ALLOWED_LINT: &str = "Pessimization: Static alloca outside of entry block";

/// Lint findings that are not allowed. A finding is a line at column 0; its
/// detail lines are indented. Allowed findings are returned separately.
fn lint_findings(stderr: &str) -> (Vec<String>, usize) {
    let (mut bad, mut allowed) = (Vec::new(), 0);
    let mut in_allowed = false;
    for line in stderr.lines().filter(|l| !l.trim().is_empty()) {
        if line.starts_with(' ') || line.starts_with('\t') {
            if !in_allowed {
                bad.push(line.to_string());
            }
        } else if line.trim() == ALLOWED_LINT {
            in_allowed = true;
            allowed += 1;
        } else {
            in_allowed = false;
            bad.push(line.to_string());
        }
    }
    (bad, allowed)
}

#[test]
fn verify_and_lint_examples_and_probes() {
    let opt = pinned_tool("opt");
    let dir = scratch_dir("lint");
    let mut sources: Vec<(String, PathBuf)> = Vec::new();
    let mut examples: Vec<_> = fs::read_dir(repo_root().join("examples"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ldx"))
        .collect();
    examples.sort();
    for path in examples {
        sources.push((
            format!("examples/{}", path.file_name().unwrap().to_string_lossy()),
            path,
        ));
    }
    for (name, _, _, source) in PROBES {
        let path = dir.join(format!("{name}.src.ldx"));
        fs::write(&path, source).unwrap();
        sources.push((format!("probe/{name}"), path));
    }

    let (mut linted, mut skipped, mut allowed_total) = (0, Vec::new(), 0);
    let mut failures = Vec::new();
    for (i, (label, src)) in sources.iter().enumerate() {
        let out = dir.join(format!("u{i}"));
        let build = compile_emit_ir(src, &out, &dir);
        if build.code != Some(0) {
            // Examples that need other flags (the stage-b proofs) are listed, not hidden.
            skipped.push(label.clone());
            continue;
        }
        let ran = run_bounded(
            Command::new(&opt)
                .arg("-passes=verify,lint")
                .arg("-disable-output")
                .arg(out.with_extension("ll")),
            &dir,
            TOOL_TIMEOUT,
        );
        linted += 1;
        let (bad, allowed) = lint_findings(&ran.stderr);
        allowed_total += allowed;
        if ran.code != Some(0) || !bad.is_empty() {
            failures.push(format!("{label}: rc {:?}\n{}", ran.code, bad.join("\n")));
        }
    }
    eprintln!("lint: {linted} linted, {allowed_total} allowed findings, skipped (no emit-ir): {skipped:?}");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        failures.is_empty(),
        "verify/lint findings with no table row:\n{}",
        failures.join("\n")
    );
    // The twelve C0 programs and the twelve probes compile; only the stage-b proofs may be skipped.
    assert!(
        linted >= 24,
        "too few linted: {linted}, skipped {skipped:?}"
    );
    assert!(
        skipped.iter().all(|s| s.contains("stage_b_exit_proof")),
        "unexpected skip: {skipped:?}"
    );
}
