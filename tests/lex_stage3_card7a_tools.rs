//! LEX-BC Stage 3 Card 7a: the four default tools written in Logicodex.
//!
//! Authority: `OD-LEX-BC-STAGE3-02`
//! (`docs/governance/lex-bc-stage3-owner-decision-tools-20261229.md`).
//! Owner answers: 1A 2A 3A 4A 5A 6A. This header is the resolved contract and
//! is meant to be carried into the PR body.
//!
//! # Tools (decision section 2)
//!
//! | Tool | Input | Output |
//! |---|---|---|
//! | `sort` | one `U64` per line; optional number to find | the sorted numbers; with a number to find: `found P` or `not found` |
//! | `count` | one text per line | each different line and how often it occurs, in order of first appearance |
//! | `tolerance` | one decimal per line, at most 3 decimals; min; max | total, pass, fail, invalid, lowest, highest |
//! | `bytes` | any UTF-8 text file | bytes, lines, sum modulo 256, CRC-32 |
//!
//! * A tool never gives a partial or shortened result. Too many lines, a line
//!   that is too long or a number that does not fit stops it with a message and
//!   an exit code.
//! * Limits are constants at the top of the file, and the help (card 7b) shows
//!   them: at least 10,000 numbers (`sort`), 1,000 different lines of at most
//!   64 bytes (`count`).
//! * A tool only reads. It is built with `console` and `storage.read` only.
//! * Results go to standard output, one item per line; messages to standard
//!   error.
//!
//! | Exit | Meaning |
//! |---|---|
//! | 0 | done; `tolerance`: nothing failed, nothing invalid |
//! | 1 | done; `tolerance`: at least one value failed or one line was invalid |
//! | 2 | wrong or missing argument |
//! | 3 | file not found, or no permission |
//! | 4 | the file is not UTF-8 text |
//! | 5 | another read error, or the result cannot be written |
//! | 6 | a limit of the tool was reached |
//! | 7 | `sort`: a line that cannot be read as a number |
//!
//! # Resolved rules (owner, binding)
//!
//! * `tools/ldx/lines.ldx` is a private shared module for line reading, BOM/CR
//!   handling and exit codes: no tool logic or API, hidden from the tool list.
//! * An unterminated final line counts. An empty file has zero lines.
//! * `sort`, `count`, `tolerance` remove one trailing CR per line and one UTF-8
//!   BOM at file start; `bytes` preserves every byte. An empty line is never
//!   skipped: `sort` exit 7, `tolerance` invalid, `count` a key. Spaces are
//!   never trimmed.
//! * `sort`: a number above 18446744073709551615 is exit 7. `tolerance`: a
//!   reading that overflows is exit 6. An invalid or out-of-range min, max or
//!   find, or min > max, is exit 2.
//! * `tolerance` grammar: optional `-`, at least one digit, optional dot with
//!   1 to 3 digits; no `+`, no exponent, no `.5`, no `5.`. Output is exactly
//!   the lines `total N`, `pass N`, `fail N`, `invalid N`, `lowest X`,
//!   `highest X`, in that order. X has no unneeded zeros; -0 prints `0`; `none`
//!   if no line is valid. Lowest and highest include failed values.
//! * `count` output is `<count> <line>`; an empty key prints the count and one
//!   space.
//! * `sort` is ascending; with find it prints only `found P`, where P is the
//!   first position (1-based), or `not found`, both exit 0.
//! * Every line-related message includes the line number, on standard error. No
//!   result is printed before all input has been read and checked.
//! * CRLF, BOM and no-final-newline files are tested.
//!
//! # Choices this test pins that the owner text does not state (reviewer: check)
//!
//! * Files: module `tools/ldx/<tool>.ldx`, short program
//!   `tools/ldx/<tool>_main.ldx`.
//! * A program reads its arguments from standard input, one per line (the card
//!   7b protocol): file, then `find`, or `min` and `max`.
//! * `bytes` output: `bytes N`, `lines N`, `sum N`, `crc32 N`.
//! * The limits are exactly 10,000 numbers and exactly 1,000 different lines.
//! * A missing or surplus argument is exit 2.
//! * The module APIs used by the importing programs below.
//!
//! "Hidden from the tool list" and help text belong to card 7b.
//!
//! Every expected value comes from the Rust model below or a hand calculation,
//! never from compiler output.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const TIME_LIMIT: Duration = Duration::from_secs(120);
const BOM: &str = "\u{feff}";
const MODULES: [&str; 5] = ["sort", "count", "tolerance", "bytes", "lines"];

// ---- Harness ----

fn tool_source(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tools/ldx")
        .join(file);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing tool source tools/ldx/{file}: {e}"))
}

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("ldx_card7a_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create directory");
        Self(path)
    }

    fn write(&self, file: &str, content: impl AsRef<[u8]>) {
        std::fs::write(self.0.join(file), content).expect("write file");
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
}

/// Runs with output in files, so a large output cannot block the child.
fn finish(mut command: Command, dir: &Path, stdin: &str) -> Ran {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let out = dir.join(format!("stdout{n}.log"));
    let err = dir.join(format!("stderr{n}.log"));
    let mut child = command
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(std::fs::File::create(&out).expect("create log"))
        .stderr(std::fs::File::create(&err).expect("create log"))
        .spawn()
        .expect("spawn");
    // A program may exit before it has read every argument.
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
        |p: &Path| String::from_utf8_lossy(&std::fs::read(p).expect("read log")).into_owned();
    Ran {
        code: status.code(),
        out: read(&out),
        err: read(&err),
    }
}

fn compile(dir: &Path, root: &str) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
    command
        .env_remove("LOGICODEX_LANG")
        .args(["compile", "--grant", "storage.read"])
        .arg(root);
    let ran = finish(command, dir, "");
    (ran.code == Some(0), ran.out + &ran.err)
}

fn copy_modules(dir: &Dir) {
    for module in MODULES {
        let file = format!("{module}.ldx");
        dir.write(&file, tool_source(&file));
    }
}

/// The compiled `<name>_main.ldx`, built once per test process.
fn tool(name: &str) -> &'static Path {
    static BUILT: [OnceLock<(Dir, PathBuf)>; 4] = [
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
    ];
    let index = MODULES.iter().position(|m| *m == name).expect("tool name");
    &BUILT[index]
        .get_or_init(|| {
            let dir = Dir::new();
            copy_modules(&dir);
            let main = format!("{name}_main");
            dir.write(&format!("{main}.ldx"), tool_source(&format!("{main}.ldx")));
            let (ok, text) = compile(&dir.0, &format!("{main}.ldx"));
            assert!(ok, "{main}.ldx did not compile\n{text}");
            let binary = dir.0.join(main);
            (dir, binary)
        })
        .1
}

fn run_in(dir: &Dir, name: &str, args: &[&str]) -> Ran {
    let stdin: String = args.iter().map(|a| format!("{a}\n")).collect();
    finish(Command::new(tool(name)), &dir.0, &stdin)
}

/// Runs tool `name` on a file holding `content`; `rest` follows the file name.
/// The file name is relative and has no digit, so a digit in a message cannot
/// come from the path.
fn run(name: &str, content: impl AsRef<[u8]>, rest: &[&str]) -> Ran {
    let dir = Dir::new();
    dir.write("in put.txt", content);
    let mut args = vec!["in put.txt"];
    args.extend_from_slice(rest);
    run_in(&dir, name, &args)
}

fn done(ran: Ran, code: i32, expected: &str, case: &str) {
    assert!(
        ran.code == Some(code) && ran.out == expected,
        "{case}: expected exit {code} and {:?}, got exit {:?}, stdout {:?}, stderr {:?}",
        shorten(expected),
        ran.code,
        shorten(&ran.out),
        shorten(&ran.err)
    );
}

/// The tool stops: the exit code, a message, nothing on standard output.
fn stops(ran: &Ran, code: i32, case: &str) {
    assert!(
        ran.code == Some(code) && ran.out.is_empty() && !ran.err.trim().is_empty(),
        "{case}: expected exit {code}, a message and no stdout; got exit {:?}, stdout {:?}, stderr {:?}",
        ran.code,
        shorten(&ran.out),
        shorten(&ran.err)
    );
}

fn stops_at(ran: Ran, code: i32, line: usize, case: &str) {
    stops(&ran, code, case);
    assert!(
        ran.err
            .split(|c: char| !c.is_ascii_digit())
            .any(|n| n == line.to_string()),
        "{case}: the message does not name line {line}: {:?}",
        shorten(&ran.err)
    );
}

fn shorten(text: &str) -> String {
    if text.chars().count() <= 400 {
        return text.to_string();
    }
    let head: String = text.chars().take(400).collect();
    format!("{head}... ({} bytes)", text.len())
}

fn lines_of<T: std::fmt::Display>(items: &[T]) -> String {
    items.iter().map(|i| format!("{i}\n")).collect()
}

/// The same content with LF, CRLF, BOM and no final newline.
fn spellings(lines: &[&str]) -> Vec<(&'static str, String)> {
    let lf = lines_of(lines);
    let crlf = lf.replace('\n', "\r\n");
    let bare = lines.join("\n");
    let mut all = vec![
        ("lf", lf.clone()),
        ("crlf", crlf.clone()),
        ("bom", format!("{BOM}{lf}")),
        ("bom+crlf", format!("{BOM}{crlf}")),
    ];
    // Without its newline an empty last line does not exist.
    if lines.last().is_some_and(|l| !l.is_empty()) {
        all.push(("no final newline", bare.clone()));
        all.push(("bom, no final newline", format!("{BOM}{bare}")));
        all.push(("final CR without LF", format!("{bare}\r")));
    }
    all
}

// ---- Independent model ----

fn model_lines(content: &str) -> Vec<&str> {
    let content = content.strip_prefix(BOM).unwrap_or(content);
    let mut lines: Vec<&str> = content.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines
        .into_iter()
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect()
}

fn model_sorted(content: &str) -> Vec<u64> {
    let mut all: Vec<u64> = model_lines(content)
        .iter()
        .map(|l| l.parse().expect("model input is valid"))
        .collect();
    all.sort_unstable();
    all
}

fn model_count(content: &str) -> String {
    let mut seen: Vec<(&str, usize)> = Vec::new();
    for line in model_lines(content) {
        match seen.iter_mut().find(|(key, _)| *key == line) {
            Some((_, n)) => *n += 1,
            None => seen.push((line, 1)),
        }
    }
    seen.iter().fold(String::new(), |mut out, (key, n)| {
        writeln!(out, "{n} {key}").expect("format");
        out
    })
}

/// A reading in thousandths, or `None` when the grammar rejects it.
fn model_milli(text: &str) -> Option<i128> {
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, fraction) = match body.split_once('.') {
        Some((w, f)) if (1..=3).contains(&f.len()) => (w, f),
        Some(_) => return None,
        None => (body, ""),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(fraction) {
        return None;
    }
    let value: i128 = format!("{whole}{fraction:0<3}").parse().ok()?;
    Some(if negative { -value } else { value })
}

fn model_show(value: i128) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let (whole, fraction) = (value.abs() / 1000, value.abs() % 1000);
    if fraction == 0 {
        return format!("{sign}{whole}");
    }
    let fraction = format!("{fraction:03}");
    format!("{sign}{whole}.{}", fraction.trim_end_matches('0'))
}

/// Expected exit code and standard output of `tolerance`.
fn model_tolerance(content: &str, min: &str, max: &str) -> (i32, String) {
    let (min, max) = (model_milli(min).unwrap(), model_milli(max).unwrap());
    let lines = model_lines(content);
    let values: Vec<i128> = lines.iter().filter_map(|l| model_milli(l)).collect();
    let pass = values.iter().filter(|v| (min..=max).contains(*v)).count();
    let fail = values.len() - pass;
    let invalid = lines.len() - values.len();
    let show = |v: Option<&i128>| v.map_or("none".to_string(), |v| model_show(*v));
    let out = format!(
        "total {}\npass {pass}\nfail {fail}\ninvalid {invalid}\nlowest {}\nhighest {}\n",
        lines.len(),
        show(values.iter().min()),
        show(values.iter().max())
    );
    (i32::from(fail + invalid > 0), out)
}

fn model_crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// (bytes, lines, sum modulo 256, CRC-32) over the untouched bytes.
fn model_bytes(data: &[u8]) -> (usize, usize, u32, u32) {
    let newlines = data.iter().filter(|b| **b == b'\n').count();
    let open = usize::from(data.last().is_some_and(|b| *b != b'\n'));
    let sum = data.iter().fold(0u32, |s, b| (s + u32::from(*b)) % 256);
    (data.len(), newlines + open, sum, model_crc32(data))
}

#[test]
fn the_model_agrees_with_hand_calculations() {
    assert_eq!(model_crc32(b"123456789"), 3_421_780_262);
    assert_eq!(
        model_bytes(b"ab\ncd"),
        (
            5,
            2,
            (97 + 98 + 10 + 99 + 100) % 256,
            model_crc32(b"ab\ncd")
        )
    );
    assert_eq!(model_lines("\u{feff}a\r\nb"), ["a", "b"]);
    assert_eq!(model_lines(""), [""; 0]);
    assert_eq!(model_lines("\n"), [""]);
    assert_eq!(model_count("b\na\nb\n\n"), "2 b\n1 a\n1 \n");
    assert_eq!(model_milli("-9.5"), Some(-9500));
    for bad in [
        "", "-", "+1", "1e3", ".5", "5.", "1.2345", " 1", "1 ", "1,5", "--1",
    ] {
        assert_eq!(model_milli(bad), None, "{bad:?}");
    }
    for (value, shown) in [
        (9800, "9.8"),
        (10_000, "10"),
        (0, "0"),
        (-500, "-0.5"),
        (1, "0.001"),
    ] {
        assert_eq!(model_show(value), shown);
    }
    assert_eq!(
        model_tolerance("980\n1000\n1020\n979\n1021\nx\n", "980", "1020"),
        (
            1,
            "total 6\npass 3\nfail 2\ninvalid 1\nlowest 979\nhighest 1021\n".to_string()
        )
    );
}

// ---- Modules, from an importing file in English and Malay ----

fn malay(source: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in source.chars().chain(std::iter::once('\0')) {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        out.push_str(match word.as_str() {
            "public" => "AWAM",
            "function" => "FUNGSI",
            "struct" => "BENTUK",
            "match" => "PADAN",
            "import" => "GUNA",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "if" => "JIKA",
            "else" => "MELAINKAN",
            "while" => "SELAGI",
            "INOUT" => "UBAH",
            "SINK" => "AMBIL",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

fn importer(source: &str) -> Dir {
    let dir = Dir::new();
    copy_modules(&dir);
    dir.write("main.ldx", source);
    dir
}

/// Runs `source` and its Malay twin; both must print `expected`.
fn module_prints(source: &str, expected: &str) {
    for (language, source) in [("en", source.to_string()), ("ms", malay(source))] {
        let dir = importer(&source);
        let (ok, text) = compile(&dir.0, "main.ldx");
        assert!(ok, "[{language}] did not compile\n{text}");
        let ran = finish(Command::new(dir.0.join("main")), &dir.0, "");
        done(ran, 0, expected, language);
    }
}

const SORT_DECLS: &str = "import sort;\n\
struct Item begin key: I64; tag: I64; end\n\
function less(a: U64, b: U64) -> Bool begin return a < b; end\n\
function item_less(a: Item, b: Item) -> Bool begin return a.key < b.key; end\n\
function show(p: Option<I64>) begin\n\
 match p begin Some(v) => begin print v; end, None => begin print 0; end end\n\
end\n";

#[test]
fn sort_module_orders_and_finds_values_above_two_to_the_63() {
    let values: [u64; 5] = [u64::MAX, 1 << 63, 0, (1 << 63) - 1, (1 << 63) + 1];
    let mut sorted = values;
    sorted.sort_unstable();
    let literals: Vec<String> = values.iter().map(|v| format!("{v}u64")).collect();
    let body = format!(
        "let a: [U64; 5] = [{}];\nsort.sort(a, 5, less);\n\
print a[0]; print a[1]; print a[2]; print a[3]; print a[4];\n\
show(sort.position(a, 5, {}u64, less));\n\
show(sort.position(a, 5, {}u64, less));\n\
show(sort.position(a, 5, 7u64, less));\n",
        literals.join(", "),
        1u64 << 63,
        u64::MAX
    );
    let position = |x: u64| sorted.iter().position(|v| *v == x).unwrap() + 1;
    let expected = format!(
        "{}{}\n{}\n0\n",
        lines_of(&sorted),
        position(1 << 63),
        position(u64::MAX)
    );
    module_prints(&format!("{SORT_DECLS}{body}"), &expected);
}

#[test]
fn sort_module_handles_empty_one_and_a_partly_filled_array() {
    let body = "let e: [U64; 0] = [];\nsort.sort(e, 0, less);\n\
show(sort.position(e, 0, 1u64, less));\n\
let one: [U64; 1] = [4u64];\nsort.sort(one, 1, less);\n\
print one[0]; show(sort.position(one, 1, 4u64, less)); show(sort.position(one, 1, 5u64, less));\n\
let part: [U64; 4] = [3u64, 2u64, 1u64, 0u64];\nsort.sort(part, 2, less);\n\
print part[0]; print part[1]; print part[2]; print part[3];\n\
show(sort.position(part, 2, 1u64, less));\n";
    module_prints(
        &format!("{SORT_DECLS}{body}"),
        "0\n4\n1\n0\n2\n3\n1\n0\n0\n",
    );
}

#[test]
fn sort_module_orders_a_user_struct_with_equal_keys() {
    // Order among equal keys is free, so only their tags' sum is checked.
    let body = "let a: [Item; 4] = [Item(2, 1), Item(1, 10), Item(2, 100), Item(0, 1000)];\n\
sort.sort(a, 4, item_less);\n\
print a[0].key; print a[1].key; print a[2].key; print a[3].key;\n\
print a[0].tag; print a[1].tag; print a[2].tag + a[3].tag;\n\
show(sort.position(a, 4, Item(2, 0), item_less));\n\
show(sort.position(a, 4, Item(3, 0), item_less));\n";
    module_prints(
        &format!("{SORT_DECLS}{body}"),
        "0\n1\n2\n2\n1000\n10\n101\n3\n0\n",
    );
}

const COUNT_DECLS: &str = "import count;\n\
function add(INOUT t: count.Table<3>, SINK k: count.Key) begin\n\
 match count.insert(t, k) begin Some(i) => begin print i; end, None => begin print 9; end end\n\
end\n\
function look(INOUT t: count.Table<3>, SINK k: count.Key) begin\n\
 match count.find(t, k) begin Some(i) => begin print i; end, None => begin print 9; end end\n\
end\n\
function old(SINK k: Option<count.Key>) begin\n\
 match k begin Some(v) => begin print v.text; end, None => begin print 9; end end\n\
end\n\
function show(INOUT t: count.Table<3>) begin\n\
 print count.size(t);\n\
 let i: I64 = 0;\n\
 while i < count.size(t) begin\n\
  let k: STR[64] = \"\";\n\
  if count.copy_key(t, i, k) begin print count.times(t, i); print k; end\n\
  i += 1;\n\
 end\n\
end\n\
let room: [I64; 3] = [0; 3];\n\
let t: count.Table<3> = count.table(room);\n";

#[test]
fn count_module_insert_find_and_capacity() {
    // empty, one below, at capacity, above capacity, and a repeat when full
    let body = "show(t);\nlook(t, count.Key(\"a\"));\n\
add(t, count.Key(\"a\")); add(t, count.Key(\"b\")); show(t);\n\
add(t, count.Key(\"c\")); show(t);\n\
add(t, count.Key(\"d\")); add(t, count.Key(\"a\")); show(t);\n\
look(t, count.Key(\"c\")); look(t, count.Key(\"d\"));\n";
    let expected = "0\n9\n\
0\n1\n2\n1\na\n1\nb\n\
2\n3\n1\na\n1\nb\n1\nc\n\
9\n0\n3\n2\na\n1\nb\n1\nc\n\
2\n9\n";
    module_prints(&format!("{COUNT_DECLS}{body}"), expected);
}

#[test]
fn count_module_replace_remove_and_swap() {
    let body = "add(t, count.Key(\"a\")); add(t, count.Key(\"b\")); add(t, count.Key(\"c\"));\n\
old(count.replace_key(t, 1, count.Key(\"é€\"))); old(count.replace_key(t, 3, count.Key(\"x\")));\n\
if count.swap_entries(t, 0, 2) begin print 1; end else begin print 0; end\n\
if count.swap_entries(t, 0, 3) begin print 1; end else begin print 0; end\n\
show(t);\n\
old(count.remove(t, 1)); old(count.remove(t, 2)); show(t);\n\
add(t, count.Key(\"z\")); show(t);\n\
old(count.remove(t, 0)); old(count.remove(t, 0)); old(count.remove(t, 0)); old(count.remove(t, 0));\n\
show(t);\n";
    let expected = "0\n1\n2\n\
b\n9\n\
1\n0\n\
3\n1\nc\n1\né€\n1\na\n\
é€\n9\n2\n1\nc\n1\na\n\
2\n3\n1\nc\n1\na\n1\nz\n\
c\na\nz\n9\n\
0\n";
    module_prints(&format!("{COUNT_DECLS}{body}"), expected);
}

#[test]
fn count_module_rejects_use_after_move() {
    let good = format!("{COUNT_DECLS}let k: count.Key = count.Key(\"a\");\nadd(t, k);\n");
    let bad = format!("{good}print k.text;\n");
    for (language, good, bad) in [
        ("en", good.clone(), bad.clone()),
        ("ms", malay(&good), malay(&bad)),
    ] {
        let (ok, text) = compile(&importer(&good).0, "main.ldx");
        assert!(ok, "[{language}] valid twin did not compile\n{text}");
        let (ok, text) = compile(&importer(&bad).0, "main.ldx");
        assert!(
            !ok && text.contains("LDX-") && text.to_lowercase().contains("mov"),
            "[{language}] expected a use-after-move diagnostic\n{text}"
        );
    }
}

const TOLERANCE_DECLS: &str = "import tolerance;\n\
function feed(INOUT r: tolerance.Report, INOUT s: STR[64]) begin\n\
 match tolerance.add(r, s) begin\n\
  Ok(p) => begin if p begin print 1; end else begin print 0; end end,\n\
  Err(e) => begin\n\
   match e begin\n\
    tolerance.ParseError::Grammar => begin print 7; end,\n\
    tolerance.ParseError::Overflow => begin print 6; end\n\
   end\n\
  end\n\
 end\n\
end\n\
function bound(o: Option<I64>) begin\n\
 match o begin Some(v) => begin print v; end, None => begin print \"none\"; end end\n\
end\n\
function show(r: tolerance.Report) begin\n\
 print r.total; print r.passed; print r.failed; print r.invalid; bound(r.lowest); bound(r.highest);\n\
end\n";

/// `lines` are fed to `tolerance.start(min, max)`; limits are in thousandths.
fn tolerance_module(min: i64, max: i64, lines: &[&str], expected: &str) {
    let mut feeds = "let s: STR[64] = \"\";\n".to_string();
    for line in lines {
        writeln!(feeds, "text_copy(s, \"{line}\");\nfeed(r, s);").expect("format");
    }
    let body = format!(
        "function go(SINK o: Option<tolerance.Report>) begin\n\
 match o begin\n Some(r) => begin\n{feeds}show(r);\n end,\n None => begin print \"range\"; end\n end\nend\n\
go(tolerance.start({min}, {max}));\n"
    );
    module_prints(&format!("{TOLERANCE_DECLS}{body}"), expected);
}

#[test]
fn tolerance_module_matrix_980_to_1020() {
    tolerance_module(
        980_000,
        1_020_000,
        &["980", "1000", "1020", "979", "1021", "x"],
        "1\n1\n1\n0\n0\n7\n6\n3\n2\n1\n979000\n1021000\n",
    );
}

#[test]
fn tolerance_module_empty_all_invalid_equal_and_reversed_limits() {
    tolerance_module(1000, 2000, &[], "0\n0\n0\n0\nnone\nnone\n");
    tolerance_module(
        1000,
        2000,
        &["", ".5", "5.", "+1"],
        "7\n7\n7\n7\n4\n0\n0\n4\nnone\nnone\n",
    );
    tolerance_module(
        5000,
        5000,
        &["5", "5.000", "5.001", "4.999"],
        "1\n1\n0\n0\n4\n2\n2\n0\n4999\n5001\n",
    );
    tolerance_module(2000, 1000, &[], "range\n");
}

#[test]
fn tolerance_module_reports_overflow_as_its_own_error() {
    // An overflowing reading is not counted; the caller stops.
    tolerance_module(
        0,
        1000,
        &["1", "999999999999999999999999999999"],
        "1\n6\n1\n1\n0\n0\n1000\n1000\n",
    );
}

#[test]
fn bytes_module_counts_parts() {
    let whole = "123456789";
    let text = "é€\r\nx";
    let (n, l, s, c) = model_bytes(whole.as_bytes());
    let (n2, l2, s2, c2) = model_bytes(text.as_bytes());
    let body = "import bytes;\n\
function show(s: bytes.Sums) begin\n\
 print bytes.byte_count(s); print bytes.line_count(s); print bytes.sum_mod(s); print bytes.crc32(s);\n\
end\n\
let a: bytes.Sums = bytes.start();\nshow(a);\n\
let p: STR[4] = \"1234\";\nbytes.feed(a, p);\ntext_copy(p, \"5678\");\nbytes.feed(a, p);\n\
text_copy(p, \"9\");\nbytes.feed(a, p);\nshow(a);\n\
let b: bytes.Sums = bytes.start();\nlet q: STR[8] = \"é€\";\ntext_push_byte(q, 13);\nbytes.feed(b, q);\n\
text_clear(q);\ntext_push_byte(q, 10);\ntext_push_byte(q, 120);\nbytes.feed(b, q);\nshow(b);\n";
    let expected = format!("0\n0\n0\n0\n{n}\n{l}\n{s}\n{c}\n{n2}\n{l2}\n{s2}\n{c2}\n");
    assert_eq!(c, 3_421_780_262);
    module_prints(body, &expected);
}

// ---- Modules: read-only arguments and parts (P0-5 V6b) ----

#[test]
fn tool_modules_read_literals_and_parts() {
    let body = "import tolerance;\nimport sort;\nimport bytes;\nimport lines;\n\
match tolerance.parse(\"1.5\") begin Ok(v) => begin print v; end, Err(e) => begin print \"bad\"; end end\n\
let s: STR[8] = \"x42y\";\n\
match sort.number(s[1..<3]) begin Some(v) => begin print v; end, None => begin print \"none\"; end end\n\
let b: bytes.Sums = bytes.start();\n\
bytes.feed(b, \"123456789\");\nprint bytes.crc32(b);\n\
let z: Bool = lines.put(\"ok\");\n";
    module_prints(body, "1500\n42\n3421780262\nok\n");
}

#[test]
fn sort_module_sorts_a_part_of_a_struct_field() {
    let body = "struct Hold begin a: [U64; 4]; end\n\
let v: [U64; 4] = [4u64, 3u64, 2u64, 1u64];\nlet h: Hold = Hold(v);\n\
sort.sort(h.a[1..<4], 3, less);\n\
print h.a[0]; print h.a[1]; print h.a[2]; print h.a[3];\n\
show(sort.position(h.a[1..<4], 3, 2u64, less));\n";
    module_prints(&format!("{SORT_DECLS}{body}"), "4\n1\n2\n3\n2\n");
}

// ---- Programs: sort ----

#[test]
fn sort_sorts_all_line_spellings() {
    let max = u64::MAX.to_string();
    let lines = ["10", &max, "9223372036854775808", "0", "10", "2"];
    let expected = lines_of(&model_sorted(&lines_of(&lines)));
    for (label, content) in spellings(&lines) {
        done(run("sort", content, &[]), 0, &expected, label);
    }
}

#[test]
fn sort_empty_and_one_line() {
    done(run("sort", "", &[]), 0, "", "empty");
    done(run("sort", BOM, &[]), 0, "", "only a BOM");
    done(run("sort", "", &["5"]), 0, "not found\n", "find in empty");
    done(run("sort", "5", &[]), 0, "5\n", "one");
}

#[test]
fn sort_find_prints_only_the_first_position() {
    let content = "30\n10\n20\n20\n18446744073709551615\n";
    let sorted = model_sorted(content);
    for find in [10, 20, 30, u64::MAX] {
        let at = sorted.iter().position(|v| *v == find).unwrap() + 1;
        done(
            run("sort", content, &[&find.to_string()]),
            0,
            &format!("found {at}\n"),
            "present",
        );
    }
    done(run("sort", content, &["25"]), 0, "not found\n", "absent");
}

#[test]
fn sort_accepts_10000_numbers_and_rejects_10001() {
    let many = |n: u64| -> String { (0..n).map(|i| format!("{}\n", i * 7919 % 10_007)).collect() };
    let content = many(10_000);
    done(
        run("sort", &content, &[]),
        0,
        &lines_of(&model_sorted(&content)),
        "10,000",
    );
    stops_at(run("sort", many(10_001), &[]), 6, 10_001, "10,001");
}

#[test]
fn sort_rejects_a_line_that_is_too_long() {
    let content = format!("1\n{}\n2\n", "1".repeat(100_000));
    stops_at(run("sort", content, &[]), 6, 2, "too long");
}

#[test]
fn sort_rejects_unreadable_and_overflowing_lines() {
    for bad in [
        "",
        "x",
        "1x",
        " 1",
        "1 ",
        "-1",
        "+1",
        "1.0",
        "1\r\r",
        "\u{feff}1",
        "18446744073709551616",
        "99999999999999999999999",
    ] {
        let content = format!("1\n2\n{bad}\n3\n");
        stops_at(run("sort", content, &[]), 7, 3, &format!("{bad:?}"));
    }
    stops_at(run("sort", "\n", &[]), 7, 1, "one empty line");
    stops_at(run("sort", "1\n\n", &[]), 7, 2, "empty last line");
    stops_at(run("sort", format!("{BOM}{BOM}1\n"), &[]), 7, 1, "two BOMs");
    stops_at(run("sort", "1\nx\n", &["1"]), 7, 2, "find, bad line");
}

#[test]
fn sort_rejects_a_bad_find_argument() {
    for bad in ["", "x", "-1", "+1", "1.5", " 1", "18446744073709551616"] {
        stops(&run("sort", "1\n", &[bad]), 2, &format!("find {bad:?}"));
    }
}

// ---- Programs: count ----

#[test]
fn count_counts_all_line_spellings_in_first_appearance_order() {
    let lines = [
        "pear", "é€", "pear", "", "Pear", " pear", "pear ", "é€", "", "😀",
    ];
    let expected = model_count(&lines_of(&lines));
    assert!(expected.contains("2 \n"), "empty key: count and one space");
    for (label, content) in spellings(&lines) {
        done(run("count", content, &[]), 0, &expected, label);
    }
}

#[test]
fn count_keeps_what_is_not_one_trailing_cr_or_a_leading_bom() {
    let content = format!("a\r\r\na\n{BOM}a\nx\ry\n");
    done(
        run("count", &content, &[]),
        0,
        &model_count(&content),
        "kept",
    );
    done(run("count", "", &[]), 0, "", "empty");
    done(run("count", BOM, &[]), 0, "", "only a BOM");
    done(run("count", "\n", &[]), 0, "1 \n", "one empty line");
}

#[test]
fn count_capacity_is_1000_different_lines() {
    let keys = |n: usize| -> String { (0..n).map(|i| format!("k{i}\n")).collect() };
    for n in [999, 1000] {
        let content = format!("{}k0\n", keys(n));
        done(
            run("count", &content, &[]),
            0,
            &model_count(&content),
            &format!("{n} different"),
        );
    }
    stops_at(run("count", keys(1001), &[]), 6, 1001, "1,001 different");
}

#[test]
fn count_line_limit_is_64_bytes() {
    for key in ["a".repeat(64), "😀".repeat(16)] {
        // The BOM and the CR are not part of the line.
        let content = format!("{BOM}{key}\r\n{key}\n");
        done(
            run("count", content, &[]),
            0,
            &format!("2 {key}\n"),
            "64 bytes",
        );
    }
    for key in [
        "a".repeat(65),
        format!("{}a", "😀".repeat(16)),
        "a".repeat(100_000),
    ] {
        let content = format!("ok\nok\n{key}\n");
        stops_at(
            run("count", content, &[]),
            6,
            3,
            &format!("{} bytes", key.len()),
        );
    }
}

// ---- Programs: tolerance ----

fn tolerance_case(content: &str, min: &str, max: &str, case: &str) {
    let (code, out) = model_tolerance(content, min, max);
    done(run("tolerance", content, &[min, max]), code, &out, case);
}

#[test]
fn tolerance_matrix_980_to_1020_in_all_line_spellings() {
    let lines = ["980", "1000", "1020", "979", "1021", "x"];
    let expected = "total 6\npass 3\nfail 2\ninvalid 1\nlowest 979\nhighest 1021\n";
    for (label, content) in spellings(&lines) {
        done(
            run("tolerance", content, &["980", "1020"]),
            1,
            expected,
            label,
        );
    }
    done(
        run("tolerance", "9.79\n9.8\n10.2\n10.201\n", &["9.80", "10.20"]),
        1,
        "total 4\npass 2\nfail 2\ninvalid 0\nlowest 9.79\nhighest 10.201\n",
        "decimal limits",
    );
}

#[test]
fn tolerance_empty_all_invalid_equal_and_all_pass() {
    tolerance_case("", "1", "2", "empty");
    tolerance_case(BOM, "1", "2", "only a BOM");
    tolerance_case("\n", "1", "2", "one empty line");
    tolerance_case("a\nb\n", "1", "2", "all invalid");
    tolerance_case("5\n5.000\n", "5", "5", "equal limits, all pass");
    tolerance_case("5.001\n4.999\n", "5", "5", "equal limits, all fail");
}

#[test]
fn tolerance_grammar() {
    let bad = [
        "",
        "-",
        "+1",
        "1e3",
        "1E3",
        ".5",
        "-.5",
        "5.",
        "1.2345",
        "1.0000",
        " 1",
        "1 ",
        "1,5",
        "--1",
        "1-",
        "1.2.3",
        "0x10",
        "1_000",
        "NaN",
        "inf",
        "\u{feff}1",
    ];
    let content = format!("1\n{}", lines_of(&bad));
    tolerance_case(&content, "0", "2", "rejected forms");
    tolerance_case(
        "0\n007\n-7\n1.5\n-1.25\n2.125\n",
        "-10",
        "10",
        "accepted forms",
    );
}

#[test]
fn tolerance_number_formatting() {
    for (reading, shown) in [
        ("9.800", "9.8"),
        ("10.000", "10"),
        ("007.50", "7.5"),
        ("100", "100"),
        ("-0", "0"),
        ("-0.000", "0"),
        ("-0.5", "-0.5"),
        ("0.001", "0.001"),
        ("-12.340", "-12.34"),
        ("1.05", "1.05"),
    ] {
        let expected =
            format!("total 1\npass 1\nfail 0\ninvalid 0\nlowest {shown}\nhighest {shown}\n");
        done(
            run("tolerance", format!("{reading}\n"), &["-100", "100"]),
            0,
            &expected,
            reading,
        );
    }
}

#[test]
fn tolerance_stops_on_overflow_and_on_a_line_that_is_too_long() {
    for reading in [
        "999999999999999999999999999999",
        "-999999999999999999999999999999.9",
    ] {
        let content = format!("1\n2\n{reading}\n3\n");
        stops_at(run("tolerance", content, &["0", "5"]), 6, 3, reading);
    }
    let content = format!("1\n{}\n", "1".repeat(100_000));
    stops_at(run("tolerance", content, &["0", "5"]), 6, 2, "too long");
}

#[test]
fn tolerance_rejects_bad_limits() {
    let huge = "999999999999999999999999999999";
    for bad in ["", "x", "+1", ".5", "5.", "1e3", "1.2345", " 1", huge] {
        stops(
            &run("tolerance", "1\n", &[bad, "5"]),
            2,
            &format!("min {bad:?}"),
        );
        stops(
            &run("tolerance", "1\n", &["0", bad]),
            2,
            &format!("max {bad:?}"),
        );
    }
    stops(&run("tolerance", "1\n", &["2", "1"]), 2, "min above max");
    stops(
        &run("tolerance", "1\n", &["0.001", "0"]),
        2,
        "min above max by 0.001",
    );
}

// ---- Programs: bytes ----

fn bytes_case(content: &str, case: &str) {
    let (n, lines, sum, crc) = model_bytes(content.as_bytes());
    done(
        run("bytes", content, &[]),
        0,
        &format!("bytes {n}\nlines {lines}\nsum {sum}\ncrc32 {crc}\n"),
        case,
    );
}

#[test]
fn bytes_small_files() {
    done(
        run("bytes", "123456789", &[]),
        0,
        // 49 + 50 + ... + 57 = 477; 477 - 256 = 221.
        "bytes 9\nlines 1\nsum 221\ncrc32 3421780262\n",
        "check value",
    );
    bytes_case("", "empty");
    bytes_case("a\nb", "no final newline");
    bytes_case("a\nb\n", "final newline");
}

#[test]
fn bytes_preserves_bom_and_crlf() {
    bytes_case(BOM, "only a BOM");
    bytes_case(&format!("{BOM}a\r\nb\r\n"), "BOM and CRLF");
    bytes_case("a\r", "lone CR");
}

#[test]
fn bytes_reads_files_longer_than_one_part() {
    bytes_case(&"0123456789\n".repeat(2000), "22,000 bytes");
    bytes_case(&"z".repeat(4097), "4,097 bytes, one line");
    // With 0, 1, 2 and 3 leading bytes, some file splits a character at any border.
    for lead in 0..4 {
        for unit in ["é", "€", "😀"] {
            let content = format!("{}{}", "a".repeat(lead), unit.repeat(5000));
            bytes_case(&content, &format!("lead {lead}, {unit}"));
        }
    }
}

// ---- All programs: arguments, files, encoding ----

const PROGRAMS: [(&str, &[&str]); 4] = [
    ("sort", &[]),
    ("count", &[]),
    ("tolerance", &["0", "5"]),
    ("bytes", &[]),
];

#[test]
fn every_program_rejects_missing_and_surplus_arguments() {
    for (name, rest) in PROGRAMS {
        stops(
            &run_in(&Dir::new(), name, &[]),
            2,
            &format!("{name}: no file"),
        );
        let surplus: &[&str] = if name == "sort" { &["1", "2"] } else { &["1"] };
        let extra = [rest, surplus].concat();
        stops(&run(name, "1\n", &extra), 2, &format!("{name}: surplus"));
    }
    stops(&run("tolerance", "1\n", &[]), 2, "tolerance: no limits");
    stops(&run("tolerance", "1\n", &["0"]), 2, "tolerance: no max");
}

#[test]
fn every_program_reports_missing_unreadable_and_other_read_errors() {
    use std::os::unix::fs::PermissionsExt;
    for (name, rest) in PROGRAMS {
        let dir = Dir::new();
        dir.write("locked", "1\n");
        std::fs::set_permissions(dir.0.join("locked"), std::fs::Permissions::from_mode(0o000))
            .expect("chmod");
        std::fs::create_dir(dir.0.join("folder")).expect("create folder");
        let args = |file: &'static str| [&[file][..], rest].concat();
        stops(
            &run_in(&dir, name, &args("absent")),
            3,
            &format!("{name}: absent"),
        );
        // Root can read a mode-000 file.
        if std::fs::read(dir.0.join("locked")).is_err() {
            stops(
                &run_in(&dir, name, &args("locked")),
                3,
                &format!("{name}: locked"),
            );
        }
        stops(
            &run_in(&dir, name, &args("folder")),
            5,
            &format!("{name}: folder"),
        );
    }
}

#[test]
fn every_program_rejects_invalid_utf8() {
    for (name, rest) in PROGRAMS {
        for byte in [128u8, 255] {
            // Early in the file, and far past one part after many good lines.
            let early = vec![b'1', b'\n', byte, b'\n'];
            let mut late = "1\n".repeat(5000).into_bytes();
            late.extend([byte, b'\n']);
            for (place, content) in [("early", early), ("late", late)] {
                stops(
                    &run(name, content, rest),
                    4,
                    &format!("{name}: byte {byte} {place}"),
                );
            }
        }
    }
}

#[test]
fn lines_is_a_shared_module_and_not_a_program() {
    let lines = tool_source("lines.ldx");
    assert!(
        !lines.contains("function main(") && !lines.contains("FUNGSI main("),
        "lines.ldx must not be a program"
    );
    assert!(
        !Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tools/ldx/lines_main.ldx")
            .exists(),
        "lines is not a tool"
    );
}

/// A result that cannot be written is never exit 0.
#[cfg(target_os = "linux")]
#[test]
fn every_program_reports_a_result_that_cannot_be_written() {
    for (name, args) in [
        ("sort", "in put.txt\n"),
        ("sort", "in put.txt\n1\n"),
        ("count", "in put.txt\n"),
        ("tolerance", "in put.txt\n0\n5\n"),
        ("bytes", "in put.txt\n"),
    ] {
        let dir = Dir::new();
        dir.write("in put.txt", "1\n2\n");
        let full = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("open /dev/full");
        let mut child = Command::new(tool(name))
            .current_dir(&dir.0)
            .stdin(Stdio::piped())
            .stdout(full)
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn");
        let _ = child
            .stdin
            .take()
            .expect("stdin")
            .write_all(args.as_bytes());
        let output = child.wait_with_output().expect("wait");
        assert_eq!(output.status.code(), Some(5), "{name} {args:?}");
        assert!(!output.stderr.is_empty(), "{name} {args:?}: no message");
    }
}
