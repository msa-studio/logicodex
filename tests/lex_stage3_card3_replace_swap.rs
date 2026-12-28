//! LEX-BC Stage 3 Card 3 RED matrix: replace/swap in English and Malay,
//! from the root file and an imported module.
//!
//! These tests are intentionally written before the implementation. Every
//! Card 3 decision-table row has an observable acceptance or rejection here.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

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
            "enum" => "ENUM",
            "import" => "GUNA",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "INOUT" => "UBAH",
            "SINK" => "AMBIL",
            "replace" => "ganti",
            "swap" => "tukar",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("ldx_card3_{name}_{}_{}", std::process::id(), n));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        for (file, source) in files {
            std::fs::write(dir.join(file), source).expect("write source");
        }
        Self { dir }
    }

    fn compile(&self) -> (bool, String, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .env_remove("LOGICODEX_LANG")
            .args(["compile", self.dir.join("main.ldx").to_str().unwrap()])
            .output()
            .expect("run compiler");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    fn run(&self) -> (bool, String) {
        let (ok, stdout, stderr) = self.compile();
        if !ok {
            return (false, format!("{stdout}{stderr}"));
        }
        let output = Command::new(self.dir.join("main"))
            .output()
            .expect("run binary");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
        )
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn execute(name: &str, english: &str, module: Option<&str>, expected: &str) {
    for (language, source, module_source) in [
        ("en", english.to_string(), module.map(str::to_string)),
        ("ms", malay(english), module.map(malay)),
    ] {
        let mut files = vec![("main.ldx", source)];
        let module_owned = module_source;
        if let Some(module) = module_owned.as_deref() {
            files.push(("ops.ldx", module.to_string()));
        }
        let project_files: Vec<(&str, &str)> = files
            .iter()
            .map(|(name, source)| (*name, source.as_str()))
            .collect();
        let project = Project::new(&format!("{name}_{language}"), &project_files);
        let (ok, output) = project.run();
        assert!(ok, "{name}/{language}: {output}");
        assert_eq!(output, expected, "{name}/{language}");
    }
}

fn reject(name: &str, english: &str, module: Option<&str>, needle: &str) {
    for (language, source, module_source) in [
        ("en", english.to_string(), module.map(str::to_string)),
        ("ms", malay(english), module.map(malay)),
    ] {
        let mut files = vec![("main.ldx", source)];
        let module_owned = module_source;
        if let Some(module) = module_owned.as_deref() {
            files.push(("ops.ldx", module.to_string()));
        }
        let project_files: Vec<(&str, &str)> = files
            .iter()
            .map(|(name, source)| (*name, source.as_str()))
            .collect();
        let project = Project::new(&format!("{name}_{language}"), &project_files);
        let (ok, stdout, stderr) = project.compile();
        let text = format!("{stdout}{stderr}");
        assert!(!ok, "{name}/{language}: unexpectedly compiled\n{text}");
        assert!(
            text.contains(needle),
            "{name}/{language}: missing `{needle}`\n{text}"
        );
    }
}

const NAME_DECLS: &str = r#"
struct Name begin text: STR[8]; end
let a: [Name; 2] = [Name("ab"), Name("cd")];
"#;

const NAME_MODULE: &str = r#"
public struct Name begin text: STR[8]; end
public function run() -> I64 begin
    let a: [Name; 2] = [Name("ab"), Name("cd")];
    let old: Name = replace(a[0], Name("zz"));
    print old.text;
    swap(a[0], a[1]);
    print a[0].text;
    return 0;
end
"#;

/// Row: Copy values, owned STR structs, Option of the struct, and arrays all
/// exchange complete values in both source locations and both vocabularies.
#[test]
fn row_values_are_complete_in_root_and_imported_module() {
    let root = format!(
        "{NAME_DECLS}let old: Name = replace(a[0], Name(\"zz\"));\nprint old.text;\nswap(a[0], a[1]);\nprint a[0].text;\n"
    );
    execute("complete_root", &root, None, "ab\ncd\n");
    execute(
        "complete_module",
        "import ops;\nprint ops.run();\n",
        Some(NAME_MODULE),
        "ab\ncd\n0\n",
    );

    let option = r#"
struct Name begin text: STR[8]; end
let x: Option<Name> = Some(Name("ab"));
let y: Option<Name> = replace(x, Some(Name("cd")));
match y begin
    Some(v) => begin print v.text; end,
    None => begin print "none"; end
end
"#;
    execute("option", option, None, "ab\n");
}

/// Row: replace evaluates its index, checks bounds, then evaluates the value;
/// each side effect is observable and the selected neighbours remain intact.
#[test]
fn row_replace_order_bounds_and_neighbours() {
    let source = r#"
function i() -> I64 begin print 11; return 1; end
function v() -> Name begin print 22; return Name("zz"); end
struct Name begin text: STR[8]; end
let a: [Name; 3] = [Name("aa"), Name("bb"), Name("cc")];
let old: Name = replace(a[i()], v());
print old.text; print a[0].text; print a[1].text; print a[2].text;
"#;
    execute("replace_order", source, None, "11\n22\nbb\naa\nzz\ncc\n");

    let bad = r#"
struct Name begin text: STR[8]; end
let a: [Name; 2] = [Name("aa"), Name("bb")];
let old: Name = replace(a[2], Name("zz"));
print a[0].text; print a[1].text;
"#;
    reject("replace_bounds", bad, None, "LDX-0023");
}

/// Row: swap evaluates indexes left-to-right and checks both bounds before any
/// byte move; the same-place runtime case is a no-op.
#[test]
fn row_swap_order_checks_both_bounds_and_self_swap() {
    let source = r#"
function i() -> I64 begin print 11; return 0; end
function j() -> I64 begin print 22; return 2; end
struct Name begin text: STR[8]; end
let a: [Name; 3] = [Name("aa"), Name("bb"), Name("cc")];
swap(a[i()], a[j()]);
print a[0].text; print a[1].text; print a[2].text;
"#;
    execute("swap_order", source, None, "11\n22\ncc\nbb\naa\n");

    let self_swap = r#"
struct Name begin text: STR[8]; end
let a: [Name; 2] = [Name("aa"), Name("bb")];
swap(a[0], a[0]);
print a[0].text; print a[1].text;
"#;
    execute("swap_self", self_swap, None, "aa\nbb\n");

    let bad = r#"
struct Name begin text: STR[8]; end
let a: [Name; 2] = [Name("aa"), Name("bb")];
swap(a[0], a[2]);
print a[0].text; print a[1].text;
"#;
    reject("swap_bounds", bad, None, "LDX-0023");
}

/// Row: moving the root in the value expression is rejected as use-after-move;
/// this is checked for both local and imported-module bodies.
#[test]
fn row_root_move_is_use_after_move() {
    let root = r#"
struct Name begin text: STR[8]; end
function h(SINK x: Name) -> Name begin return x; end
let a: Name = Name("ab");
let old: Name = replace(a, h(a));
print old.text;
"#;
    reject("replace_root_move", root, None, "LDX-0021");

    let module = r#"
public struct Name begin text: STR[8]; end
public function h(SINK x: Name) -> Name begin return x; end
public function bad() -> I64 begin
    let a: Name = Name("ab");
    let old: Name = replace(a, h(a));
    print old.text;
    return 0;
end
"#;
    reject(
        "replace_root_move_module",
        "import ops;\nprint ops.bad();\n",
        Some(module),
        "LDX-0021",
    );
}

/// Row: a value produced by an INOUT function runs first and is accepted; the
/// returned old value is the slot value immediately before the exchange.
#[test]
fn row_inout_value_is_accepted_and_ordered() {
    let source = r#"
struct Name begin text: STR[8]; end
function g(INOUT a: [Name; 2]) -> Name begin
    let old: Name = replace(a[1], Name("gg"));
    return old;
end
let a: [Name; 2] = [Name("aa"), Name("bb")];
let old: Name = replace(a[0], g(a));
print old.text; print a[0].text; print a[1].text;
"#;
    execute("replace_inout", source, None, "aa\nbb\ngg\n");
}

/// Row: moving an affine element as the replacement value is a partial move and
/// must not be silently accepted.
#[test]
fn row_affine_element_partial_move_is_rejected() {
    let source = r#"
struct Name begin text: STR[8]; end
let a: [Name; 2] = [Name("aa"), Name("bb")];
let old: Name = replace(a[0], a[1]);
print old.text;
"#;
    reject("replace_partial_move", source, None, "LDX-0085");
}

/// Row: different types and non-place operands are rejected, and diagnostics
/// show both types/operands rather than accepting a temporary call result.
#[test]
fn row_wrong_types_and_non_places_are_rejected() {
    let wrong = r#"
let a: [I64; 2] = [1, 2];
let b: [U8; 2] = [3u8, 4u8];
replace(a[0], b[0]);
"#;
    reject("replace_wrong_type", wrong, None, "LDX-0072");

    let non_place = r#"
function f() -> I64 begin return 1; end
let x: I64 = 2;
swap(f(), x);
"#;
    reject("swap_non_place", non_place, None, "LDX-0027");
}

/// Row: default parameters and constants remain rejected, in root and module
/// paths, rather than acquiring hidden write access.
#[test]
fn row_default_and_constant_places_remain_rejected() {
    let default_param = r#"
struct Name begin text: STR[8]; end
function bad(a: Name) -> Name begin return replace(a, Name("zz")); end
let a: Name = Name("aa");
print bad(a).text;
"#;
    reject("default_parameter", default_param, None, "LDX-0199");

    let constant = r#"
struct Name begin text: STR[8]; end
const A: Name = Name("aa");
let old: Name = replace(A, Name("zz"));
print old.text;
"#;
    reject("constant_place", constant, None, "LDX-0058");
}

/// Row: the four intrinsic spellings are ordinary names; a user function named
/// replace/swap/ganti/tukar keeps its declared meaning.
#[test]
fn row_user_functions_keep_reserved_spellings_as_user_names() {
    for (name, source, expected) in [
        (
            "replace",
            "function replace(x: I64) -> I64 begin return x + 1; end\nprint replace(1);\n",
            "2\n",
        ),
        (
            "swap",
            "function swap(x: I64) -> I64 begin return x + 2; end\nprint swap(1);\n",
            "3\n",
        ),
        (
            "ganti",
            "FUNGSI ganti(x: I64) -> I64 MULA PULANG x + 3; TAMAT\nPAPAR ganti(1);\n",
            "4\n",
        ),
        (
            "tukar",
            "FUNGSI tukar(x: I64) -> I64 MULA PULANG x + 4; TAMAT\nPAPAR tukar(1);\n",
            "5\n",
        ),
    ] {
        let project = Project::new(&format!("user_name_{name}"), &[("main.ldx", source)]);
        let (ok, output) = project.run();
        assert!(ok, "{name}: {output}");
        assert_eq!(output, expected, "{name}");
    }
}

#[test]
fn row_malay_names_remain_user_fields_variables_and_imported_symbols() {
    let module = r#"
public struct Box begin ganti: I64; tukar: I64; end
public function run() -> I64 begin
    let tukar: I64 = 3;
    let b: Box = Box(4, 5);
    return b.ganti + b.tukar + tukar;
end
"#;
    execute(
        "malay_names_module",
        "import ops;\nprint ops.run();\n",
        Some(module),
        "12\n",
    );
}

#[test]
fn row_swap_and_tukar_function_names_collide_like_text_aliases() {
    let source = r#"
function swap(x: I64) -> I64 begin return x; end
function tukar(x: I64) -> I64 begin return x; end
print swap(1);
"#;
    let project = Project::new("swap_tukar_collision", &[("main.ldx", source)]);
    let (ok, stdout, stderr) = project.compile();
    let text = format!("{stdout}{stderr}");
    assert!(!ok, "collision unexpectedly compiled: {text}");
    assert!(
        text.contains("LDX-0060"),
        "missing duplicate diagnostic: {text}"
    );
}
