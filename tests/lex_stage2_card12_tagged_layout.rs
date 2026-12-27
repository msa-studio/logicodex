//! LEX-BC Stage 2 Card 12 split (a) (RFC `rfc-lex-bc.md` P0-3, LEX-D6): an
//! `Option`, `Result` or generic enum instance is a tag plus the largest
//! payload, laid out by `LayoutEngine` alone.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::path::{Path, PathBuf};
use std::process::Command;

use logicodex::hir::SymbolTable;
use logicodex::types::layout::LayoutEngine;
use logicodex::types::TypeRegistry;

fn lower(source: &str) -> TypeRegistry {
    let dict = Path::new(env!("CARGO_MANIFEST_DIR")).join("dict/core_map.json");
    let lexicon = logicodex::lexer::Lexicon::from_path(&dict).expect("load dictionary");
    let tokens = logicodex::lexer::Lexer::new(source, &lexicon)
        .tokenize()
        .expect("tokenize");
    let program = logicodex::parser::Parser::new(tokens)
        .with_pipeline(logicodex::parser::CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    logicodex::hir::LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    }
    .lower_program_with_metadata(program)
    .expect("lower");
    types
}

/// `(size, alignment, [(field, offset)])` of a tagged instance.
fn shape(types: &TypeRegistry, name: &str) -> (usize, usize, Vec<(String, usize)>) {
    let (_, instance) = types.find_struct_by_name(name).expect(name);
    let layout = LayoutEngine::native(types)
        .tagged_layout(instance)
        .expect("tagged layout");
    let fields = layout
        .fields
        .iter()
        .map(|f| (f.name.clone(), f.offset_bytes))
        .collect();
    (layout.total_size_bytes, layout.alignment_bytes, fields)
}

#[test]
fn layout_engine_overlaps_payloads_after_the_tag() {
    let types = lower(
        "struct Three begin a: I64; b: I64; c: I64; end\n\
enum Either<A, B> begin Left(A); Right(B); Empty; end\n\
function a(x: Option<I64>, y: Result<I64, I64>, z: Either<Bool, Three>) -> I64 begin return 0; end\n\
function b(x: Either<Bool, U8>, y: Option<Option<U8>>, z: Either<STR[9], I32>, w: Option<Unit>) -> I64 begin return 0; end\n\
function main() -> I64 begin return 0; end\n",
    );
    for (name, size) in [
        ("Option<I64>", 16),
        ("Result<I64,I64>", 16),
        ("Either<Bool,Three>", 32),
        ("Either<Bool,U8>", 16),
        ("Option<U8>", 16),
        ("Option<Option<U8>>", 24),
        ("Option<Unit>", 16),
        ("Either<STR[9],I32>", 24),
    ] {
        let (total, align, fields) = shape(&types, name);
        assert_eq!((total, align), (size, 8), "{name}");
        assert_eq!(fields[0], ("tag".to_string(), 0), "{name}");
        assert!(
            fields[1..].iter().all(|(_, offset)| *offset == 8),
            "{name}: {fields:?}"
        );
    }
    assert_eq!(shape(&types, "Result<I64,I64>").2.len(), 3);
}

fn project(name: &str, main: &str, module: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_card12_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project");
    std::fs::write(dir.join("main.ldx"), main).expect("write source");
    if let Some(module) = module {
        std::fs::write(dir.join("ops.ldx"), module).expect("write module");
    }
    dir
}

#[test]
fn codegen_stores_an_instance_at_the_engine_size() {
    let dir = project(
        "ir",
        "function main() -> I64 begin\n    let r: Result<I64, I64> = Ok(1);\n    return 0;\nend\n",
        None,
    );
    let compile = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(&dir)
        .args(["compile", "main.ldx", "--emit-ir"])
        .output()
        .expect("compile");
    assert!(
        compile.status.success(),
        "{}",
        ldx::categories(&String::from_utf8_lossy(&compile.stderr))
    );
    let ir = std::fs::read_to_string(dir.join("main.ll")).expect("IR");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(ir.contains("alloca { i64, i64 }"), "{ir}");
    assert!(!ir.contains("{ i64, i64, i64 }"), "{ir}");
}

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
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "struct" => "BENTUK",
            "enum" => "PILIHAN",
            "match" => "PADAN",
            "Some" => "ADA",
            "None" => "TIADA",
            "Ok" => "JADI",
            "Err" => "RALAT",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// `body` at the root and in an imported function, in both languages, prints
/// `expected`.
fn prints(name: &str, decls: &str, body: &str, expected: &str) {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    let root = format!("{decls}{body}");
    let module = format!("public function run() -> I64 begin\n{body}return 0;\nend\n{decls}");
    let main = "import ops;\nlet r: I64 = ops.run();\n";
    for (form, main, module) in [
        ("en_root", root.clone(), None),
        ("ms_root", malay(&root), None),
        ("en_module", main.to_string(), Some(module.clone())),
        ("ms_module", main.to_string(), Some(malay(&module))),
    ] {
        let dir = project(&format!("{name}_{form}"), &main, module.as_deref());
        let compile = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .current_dir(&dir)
            .args(["compile", "main.ldx"])
            .output()
            .expect("compile");
        assert!(
            compile.status.success(),
            "{form}\n{main}\n{module:?}\n{}",
            ldx::categories(&String::from_utf8_lossy(&compile.stderr))
        );
        let run = Command::new(dir.join("main")).output().expect("run");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(run.status.code(), Some(0), "{form}");
        assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{form}");
    }
}

fn show(ty: &str, name: &str) -> String {
    let arms = if ty.starts_with("Option") {
        "Some(v) => begin print v; end,\n None => begin print 0; end"
    } else {
        "Ok(v) => begin print v; end,\n Err(e) => begin print e; end"
    };
    format!(
        "function {name}(x: {ty}) -> I64 begin\n match x begin\n {arms}\n end\n return 0;\nend\n"
    )
}

#[test]
fn full_width_payloads_round_trip() {
    let decls = format!(
        "{}{}",
        show("Option<I64>", "o"),
        show("Result<I64, I64>", "r")
    );
    prints(
        "limits",
        &decls,
        "let max: I64 = 9223372036854775807;\n\
let min: I64 = -9223372036854775807 - 1;\n\
let a: Option<I64> = Some(min);\nlet b: Result<I64, I64> = Ok(max);\n\
let c: Result<I64, I64> = Err(min);\nlet d: Option<I64> = Some(max);\n\
let n: I64 = o(a);\nlet p: I64 = r(b);\nlet q: I64 = r(c);\nlet s: I64 = o(d);\n",
        "-9223372036854775808\n9223372036854775807\n-9223372036854775808\n9223372036854775807\n",
    );
}

#[test]
fn copies_are_independent() {
    let decls = format!(
        "struct Box2 begin r: Result<I64, I64>; after: I64; end\n{}",
        show("Result<I64, I64>", "r")
    );
    prints(
        "copies",
        &decls,
        "let a: Result<I64, I64> = Ok(1);\nlet b: Result<I64, I64> = a;\na = Err(2);\n\
let n: I64 = r(a);\nn = r(b);\n\
let xs: [Result<I64, I64>; 2] = [Ok(3), Err(4)];\nlet ys: [Result<I64, I64>; 2] = xs;\n\
xs[1] = Ok(5);\nn = r(xs[1]);\nn = r(ys[1]);\n\
let s: Box2 = Box2(Err(6), 7);\nlet t: Box2 = s;\ns.r = Ok(8);\n\
n = r(s.r);\nn = r(t.r);\nprint t.after;\n",
        "2\n1\n5\n4\n8\n6\n7\n",
    );
}

#[test]
fn mixed_payload_sizes_share_storage() {
    let decls = "struct Three begin a: I64; b: I64; c: I64; end\n\
enum Either<A, B> begin Left(A); Right(B); Empty; end\n\
function inner(x: Either<I64, I64>) -> I64 begin\n match x begin\n\
 Either::Left(v) => begin print v; end,\n\
 Either::Right(v) => begin print v + 1; end,\n\
 Either::Empty => begin print 98; end\n end\n return 0;\nend\n\
function show(x: Either<U8, Either<I64, I64>>) -> I64 begin\n match x begin\n\
 Either::Left(v) => begin print v; end,\n\
 Either::Right(e) => begin return inner(e); end,\n\
 Either::Empty => begin print 99; end\n end\n return 0;\nend\n\
function sum(x: Option<Three>) -> I64 begin\n match x begin\n\
 Some(t) => begin print t.a + t.b + t.c; end,\n\
 None => begin print 0; end\n end\n return 0;\nend\n";
    prints(
        "mixed",
        decls,
        "let a: Either<U8, Either<I64, I64>> = Either::Left(200);\n\
let b: Either<U8, Either<I64, I64>> = Either::Right(Either::Right(-7));\n\
let c: Either<U8, Either<I64, I64>> = Either::Empty;\n\
let n: I64 = show(a);\nn = show(b);\nn = show(c);\nb = a;\nn = show(b);\n\
let s: Option<Three> = Some(Three(1, 2, 3));\nlet t: Option<Three> = s;\nn = sum(t);\n",
        "200\n-6\n99\n200\n6\n",
    );
}

#[test]
fn a_unit_payload_stays_inside_its_instance() {
    prints(
        "unit",
        "function u() begin\n let n: I64 = 0;\nend\n",
        "let x: [U64; 1] = [18446744073709551615u64];\n\
let o: Option<Unit> = Some(u());\nprint x[0];\n",
        "18446744073709551615\n",
    );
}

#[test]
fn a_large_payload_is_copied_whole() {
    prints(
        "large",
        "",
        "let x: [I64; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 9];\n\
let a: Option<[I64; 9]> = Some(x);\n\
let b: Option<[I64; 9]> = a;\nlet z: [I64; 9] = [0, 0, 0, 0, 0, 0, 0, 0, 0];\n\
a = Some(z);\nmatch b begin\n Some(v) => begin print v[0] + v[8]; end,\n\
None => begin print 0; end\n end\nmatch a begin\n Some(w) => begin print w[8]; end,\n\
None => begin print 1; end\n end\n",
        "10\n0\n",
    );
}
