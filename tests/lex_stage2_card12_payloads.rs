//! LEX-BC Stage 2 Card 12 split (b) (RFC `rfc-lex-bc.md` P0-3, DF-4): enum
//! variants hold several values of any sized type, laid out by `LayoutEngine`.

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

/// `(size, alignment, field offsets)` of a tagged instance.
fn shape(types: &TypeRegistry, name: &str) -> (usize, usize, Vec<usize>) {
    let (_, instance) = types.find_struct_by_name(name).expect(name);
    let layout = LayoutEngine::native(types)
        .tagged_layout(instance)
        .expect("tagged layout");
    let offsets = layout.fields.iter().map(|f| f.offset_bytes).collect();
    (layout.total_size_bytes, layout.alignment_bytes, offsets)
}

#[test]
fn values_of_a_variant_follow_each_other_and_variants_overlap() {
    let types = lower(
        "enum E begin A(U8, I64); B(U8, U8, I32, U16); C; end\n\
function main() -> I64 begin\n return 0;\nend\n",
    );
    assert_eq!(shape(&types, "E"), (24, 8, vec![0, 8, 16, 8, 9, 12, 16]));
}

#[test]
fn registry_struct_sizes_come_from_the_layout_engine() {
    let types = lower(
        "struct S begin a: [I64; 3]; b: U8; o: Option<Pt>; end\n\
struct Pt begin x: I64; y: I64; end\n\
function main() -> I64 begin\n return 0;\nend\n",
    );
    let (_, s) = types.find_struct_by_name("S").expect("S");
    assert_eq!(s.total_size_bytes, 24 + 8 + 24);
    let offsets: Vec<usize> = s.fields.iter().map(|f| f.offset_bytes).collect();
    assert_eq!(offsets, vec![0, 24, 32]);
}

fn project(name: &str, main: &str, module: Option<&str>) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ldx_card12b_{name}_{}_{seq}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project");
    std::fs::write(dir.join("main.ldx"), main).expect("write source");
    if let Some(module) = module {
        std::fs::write(dir.join("ops.ldx"), module).expect("write module");
    }
    dir
}

fn compile(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("compile");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

#[test]
fn codegen_uses_the_engine_size_and_byte_offsets() {
    let dir = project(
        "ir",
        "enum E begin A(U8, U8, I64); B; end\n\
function main() -> I64 begin\n let e: E = E::A(1u8, 2u8, 3);\n return 0;\nend\n",
        None,
    );
    let (ok, text) = compile(&dir, &["compile", "main.ldx", "--emit-ir"]);
    assert!(ok, "{text}");
    let ir = std::fs::read_to_string(dir.join("main.ll")).expect("IR");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(ir.contains("alloca { i64, i64, i64 }"), "{ir}");
    for offset in [8, 9, 16] {
        let gep = format!("getelementptr inbounds i8, ptr %struct_E_tmp, i64 {offset}");
        let short = format!("i8, ptr %struct_E_tmp, i64 {offset}");
        assert!(ir.contains(&gep) || ir.contains(&short), "{offset}\n{ir}");
    }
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

/// The root and imported forms of one program, in both languages.
fn forms(decls: &str, body: &str) -> [(&'static str, String, Option<String>); 4] {
    let root = format!("{decls}{body}");
    let module = format!("public function run() -> I64 begin\n{body}return 0;\nend\n{decls}");
    let main = "import ops;\nlet r: I64 = ops.run();\n".to_string();
    [
        ("en_root", root.clone(), None),
        ("ms_root", malay(&root), None),
        ("en_module", main.clone(), Some(module.clone())),
        ("ms_module", main, Some(malay(&module))),
    ]
}

fn run_project(name: &str, main: &str, module: Option<&str>, expected: &str) {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    let dir = project(name, main, module);
    let (ok, text) = compile(&dir, &["compile", "main.ldx"]);
    assert!(ok, "{name}\n{main}\n{module:?}\n{text}");
    let run = Command::new(dir.join("main")).output().expect("run");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(run.status.code(), Some(0), "{name}");
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{name}");
}

fn prints(name: &str, decls: &str, body: &str, expected: &str) {
    for (form, main, module) in forms(decls, body) {
        run_project(
            &format!("{name}_{form}"),
            &main,
            module.as_deref(),
            expected,
        );
    }
}

#[test]
fn a_plain_variant_holds_several_values() {
    prints(
        "multi",
        "enum E begin A(I64); B; C(U8, I64); D(I64, I64, I64); end\n\
function show(e: E) -> I64 begin\n match e begin\n\
 E::A(v) => begin print v; end,\n\
 E::B => begin print 0; end,\n\
 E::C(b, at) => begin print b; print at; end,\n\
 E::D(x, y, z) => begin print x; print y; print z; end\n end\n return 0;\nend\n",
        "let n: I64 = show(E::A(-9223372036854775807 - 1));\nn = show(E::B);\n\
let c: E = E::C(255u8, 9223372036854775807);\nn = show(c);\nn = show(E::D(1, 2, 3));\n",
        "-9223372036854775808\n0\n255\n9223372036854775807\n1\n2\n3\n",
    );
}

#[test]
fn a_generic_variant_holds_several_values() {
    prints(
        "generic_multi",
        "enum P<T, U> begin Two(T, U); Same(T, T); None_; end\n\
function show(p: P<U8, I64>) -> I64 begin\n match p begin\n\
 P::Two(a, b) => begin print a; print b; end,\n\
 P::Same(a, b) => begin print a; print b; end,\n\
 P::None_ => begin print 0; end\n end\n return 0;\nend\n",
        "let n: I64 = show(P::Two(1u8, 2));\nn = show(P::Same(3u8, 4u8));\nn = show(P::None_);\n\
let q: P<Bool, I64> = P::Two(true, 5);\n\
match q begin\n P::Two(a, b) => begin print a; print b; end,\n\
 P::Same(a, c) => begin print a; end,\n P::None_ => begin print 0; end\n end\n",
        "1\n2\n3\n4\n0\n1\n5\n",
    );
}

#[test]
fn a_payload_may_be_any_sized_type() {
    prints(
        "sized",
        "enum Colour begin Red; Green; end\n\
struct Pt begin x: I64; y: I64; end\n\
enum Inner begin Num(I64); Nil; end\n\
enum V begin\n S(Pt); U(Inner); C(Colour); A([I64; 3]); F(F32, F64); T(STR[8], U8);\n\
 O(Option<Pt>); R(Result<Pt, Inner>);\nend\n\
function inner(i: Inner) -> I64 begin\n match i begin\n\
 Inner::Num(n) => begin print n; end,\n Inner::Nil => begin print 40; end\n end\n return 0;\nend\n\
function point(o: Option<Pt>) -> I64 begin\n match o begin\n\
 Some(p) => begin print p.x + p.y; end,\n None => begin print 41; end\n end\n return 0;\nend\n",
        "let v: V = V::S(Pt(1, 2));\n\
match v begin\n V::S(p) => begin print p.y; end,\n _ => begin print 99; end\n end\n\
let w: V = V::U(Inner::Num(7));\n\
match w begin\n V::U(i) => begin let n: I64 = inner(i); end,\n _ => begin print 99; end\n end\n\
let c: V = V::C(Colour::Green);\n\
match c begin\n V::C(k) => begin if k == Colour::Green begin print 8; end end,\n\
 _ => begin print 99; end\n end\n\
let xs: [I64; 3] = [4, 5, 6];\nlet a: V = V::A(xs);\n\
match a begin\n V::A(x) => begin print x[0] + x[2]; end,\n _ => begin print 99; end\n end\n\
let f: V = V::F(1.5f32, 2.25);\n\
match f begin\n V::F(s, d) => begin if s == 1.5f32 begin print 15; end if d == 2.25 begin print 225; end end,\n _ => begin print 99; end\n end\n\
let t: V = V::T(\"hello\", 3u8);\n\
match t begin\n V::T(s, n) => begin print s; print n; end,\n _ => begin print 99; end\n end\n\
let o: V = V::O(Some(Pt(10, 20)));\n\
match o begin\n V::O(p) => begin let n: I64 = point(p); end,\n _ => begin print 99; end\n end\n\
let r: V = V::R(Err(Inner::Nil));\n\
match r begin\n V::R(x) => begin\n match x begin\n\
 Ok(p) => begin print p.x; end,\n Err(e) => begin let n: I64 = inner(e); end\n end\n end,\n\
 _ => begin print 99; end\n end\n",
        "2\n7\n8\n10\n15\n225\nhello\n3\n30\n40\n",
    );
}

#[test]
fn a_type_declared_later_may_be_a_payload() {
    prints(
        "later",
        "struct Holder begin o: Option<Pt>; e: E; end\n\
function get(h: Holder) -> I64 begin\n match h.o begin\n\
 Some(p) => begin print p.x; end,\n None => begin print 0; end\n end\n\
match h.e begin\n E::One(p, f) => begin print p.y; match f begin\n\
 F::Two(n) => begin print n; end\n end end\n end\n return 0;\nend\n\
function none() -> Option<Pt> begin\n return None;\nend\n\
enum E begin One(Pt, F); end\n\
enum F begin Two(I64); end\n\
struct Pt begin x: I64; y: I64; end\n",
        "let h: Holder = Holder(Some(Pt(1, 2)), E::One(Pt(3, 4), F::Two(5)));\n\
let n: I64 = get(h);\n",
        "1\n4\n5\n",
    );
}

#[test]
fn only_the_built_variant_runs_its_values_once_left_to_right() {
    prints(
        "order",
        "enum E<T> begin Two(T, T); Other(T); end\n\
function say(n: I64) -> I64 begin\n print n;\n return n;\nend\n",
        "let e: E<I64> = E::Two(say(1), say(2));\n\
match e begin\n E::Two(a, b) => begin print a + b; end,\n\
 E::Other(c) => begin print c; end\n end\n",
        "1\n2\n3\n",
    );
}

#[test]
fn a_copy_of_an_enum_is_independent() {
    prints(
        "copy",
        "struct Pt begin x: I64; y: I64; end\n\
enum E begin P(Pt, [I64; 2]); N; end\n\
function show(e: E) -> I64 begin\n match e begin\n\
 E::P(p, a) => begin print p.x; print a[1]; end,\n E::N => begin print 0; end\n end\n return 0;\nend\n",
        "let p: Pt = Pt(1, 2);\nlet xs: [I64; 2] = [3, 4];\n\
let a: E = E::P(p, xs);\np.x = 100;\nxs[1] = 100;\nlet b: E = a;\n\
a = E::N;\nlet n: I64 = show(a);\nn = show(b);\n",
        "0\n1\n4\n",
    );
}

#[test]
fn an_imported_enum_is_built_matched_and_nested() {
    let module = "public enum Shape begin Dot(I64, I64); Label(I32); Nothing; end\n\
public function make() -> Shape begin\n return Shape::Dot(1, 2);\nend\n";
    let main = "import ops;\n\
enum Boxed begin One(ops.Shape); end\n\
function show(s: ops.Shape) -> I64 begin\n match s begin\n\
 ops.Shape::Dot(a, b) => begin print a; print b; end,\n\
 ops.Shape::Label(t) => begin print t; end,\n\
 ops.Shape::Nothing => begin print 0; end\n end\n return 0;\nend\n\
let n: I64 = show(ops.make());\nn = show(ops.Shape::Label(9i32));\n\
n = show(ops.Shape::Nothing);\nlet x: Boxed = Boxed::One(ops.Shape::Dot(3, 4));\n\
match x begin\n Boxed::One(s) => begin n = show(s); end\n end\n";
    run_project("imported_en", main, Some(module), "1\n2\n9\n0\n3\n4\n");
    run_project(
        "imported_ms",
        &malay(main),
        Some(&malay(module)),
        "1\n2\n9\n0\n3\n4\n",
    );
}

/// Every form fails with exactly one diagnostic of `code`, in both languages.
/// Returns the English and Malay `(span, message)` of the root form.
fn rejects(name: &str, decls: &str, body: &str, code: &str) -> [(String, String); 2] {
    let mut root = Vec::new();
    for (form, main, module) in forms(decls, body) {
        let dir = project(&format!("{name}_{form}"), &main, module.as_deref());
        for lang in ["en", "ms"] {
            let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{form} {lang}: accepted\n{main}\n{module:?}");
            let codes: Vec<&str> = text.lines().filter(|l| l.starts_with("code:")).collect();
            assert_eq!(codes, [format!("code: {code}")], "{form} {lang}: {text}");
            assert!(!text.contains("__ldx_"), "{form} {lang}: {text}");
            assert!(!text.contains("0:0"), "{form} {lang}: {text}");
            if form == "en_root" {
                let mut lines = text.lines().skip_while(|l| !l.starts_with("code:")).skip(1);
                let span = lines.next().unwrap_or_default().to_string();
                let message = lines.next().unwrap_or_default().to_string();
                root.push((span, message));
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    [root[0].clone(), root[1].clone()]
}

fn recursive(name: &str, decls: &str, enum_name: &str, variant: &str, at: &str) {
    let [en, ms] = rejects(name, decls, "let n: I64 = 0;\n", "LDX-0200");
    assert_eq!(
        en.1,
        format!("Error: Enum `{enum_name}` contains itself through variant `{variant}`, so it has no fixed size"),
        "{name}"
    );
    assert_eq!(
        ms.1,
        format!("Ralat: Enum `{enum_name}` mengandungi dirinya sendiri melalui varian `{variant}`, jadi saiznya tidak tetap"),
        "{name}"
    );
    assert!(
        en.0.starts_with(&format!("span: main.ldx:{at}-")),
        "{}",
        en.0
    );
}

#[test]
fn a_recursive_enum_is_rejected_once_per_cycle() {
    recursive(
        "direct",
        "enum E begin\n A(E);\n B(E, E);\nend\n",
        "E",
        "A",
        "2:2",
    );
    recursive(
        "two",
        "enum A begin\n Z;\n X(B);\nend\nenum B begin\n Y(A);\nend\n",
        "A",
        "X",
        "3:2",
    );
    recursive(
        "struct",
        "struct S begin e: E; end\nenum E begin\n N;\n W(I64, S);\nend\n",
        "E",
        "W",
        "4:2",
    );
    recursive(
        "option",
        "enum E begin\n B;\n A(Option<E>);\nend\n",
        "E",
        "A",
        "3:2",
    );
    recursive(
        "result",
        "enum E begin\n B;\n A(Result<I64, E>);\nend\n",
        "E",
        "A",
        "3:2",
    );
    recursive(
        "array",
        "enum E begin\n B;\n A([E; 2]);\nend\n",
        "E",
        "A",
        "3:2",
    );
    recursive(
        "generic",
        "enum L<T> begin\n Cons(T, L<T>);\n Nil;\nend\n",
        "L",
        "Cons",
        "2:2",
    );
    recursive(
        "through_generic",
        "enum W<T> begin V(T); N; end\nenum E begin\n A(W<E>);\nend\n",
        "E",
        "A",
        "3:2",
    );
    recursive(
        "growing",
        "enum G<T> begin\n A(G<[T; 2]>);\n N;\nend\n",
        "G",
        "A",
        "2:2",
    );
}

#[test]
fn a_type_parameter_that_is_not_stored_makes_no_cycle() {
    prints(
        "phantom",
        "enum W<T> begin N; V(I64); end\nenum E begin A(W<E>); B; end\n",
        "let e: E = E::B;\nmatch e begin\n E::A(w) => begin print 1; end,\n E::B => begin print 2; end\n end\n",
        "2\n",
    );
}

fn mismatch(name: &str, decls: &str, body: &str, fields: [&str; 5], at: &str) {
    let [variant_enum, variant, index, expected, actual] = fields;
    let [en, ms] = rejects(name, decls, body, "LDX-0201");
    assert_eq!(
        en.1,
        format!("Error: Value {index} of variant `{variant_enum}::{variant}` has the wrong type: expected {expected}, got {actual}"),
        "{name}"
    );
    assert_eq!(
        ms.1,
        format!("Ralat: Nilai {index} bagi varian `{variant_enum}::{variant}` salah jenis: dijangka {expected}, diterima {actual}"),
        "{name}"
    );
    assert!(
        en.0.starts_with(&format!("span: main.ldx:{at}")),
        "{}",
        en.0
    );
}

#[test]
fn a_value_of_the_wrong_type_is_named_and_positioned() {
    mismatch(
        "plain",
        "enum E begin A(I64, Bool); end\n",
        "let e: E = E::A(1, 2);\n",
        ["E", "A", "2", "Bool", "I64"],
        "2:20-",
    );
    mismatch(
        "generic",
        "enum P<T> begin Two(T, T); end\n",
        "let e: P<I64> = P::Two(true, 2);\n",
        ["P", "Two", "1", "I64", "Bool"],
        "2:24-",
    );
    mismatch(
        "option",
        "",
        "let o: Option<I64> = Some(true);\n",
        ["Option", "Some", "1", "I64", "Bool"],
        "1:",
    );
}

#[test]
fn a_wrong_number_of_values_keeps_its_code() {
    let decls = "enum E begin A(I64, I64); B; end\n";
    rejects("few", decls, "let e: E = E::A(1);\n", "LDX-0014");
    rejects("none", decls, "let e: E = E::A;\n", "LDX-0014");
    rejects("unit", decls, "let e: E = E::B(1);\n", "LDX-0014");
    rejects(
        "pattern",
        decls,
        "let e: E = E::B;\nmatch e begin\n E::A(x) => begin print x; end,\n E::B => begin print 0; end\n end\n",
        "LDX-0014",
    );
}

#[test]
fn the_instance_of_a_payload_enum_is_not_a_constructor() {
    rejects(
        "call",
        "enum E begin A(I64); B; end\n",
        "let e: E = E(0, 5);\n",
        "LDX-0123",
    );
}

#[test]
fn a_moved_payload_cannot_be_used_again() {
    let decls = "enum E begin T(STR[8], STR[8], I64); N; end\n";
    let take = "match e begin\n E::T(a, b, n) => begin print a; print b; print n; end,\n E::N => begin print 0; end\n end\n";
    let make = "let e: E = E::T(\"a\", \"b\", 1);\n";
    prints("moved_ok", decls, &format!("{make}{take}"), "a\nb\n1\n");
    rejects("after", decls, &format!("{make}{take}{take}"), "LDX-0021");
    rejects(
        "branch",
        decls,
        &format!("{make}let c: Bool = true;\nif c begin\n{take}end\nlet f: E = e;\n"),
        "LDX-0020",
    );
    rejects(
        "loop",
        decls,
        &format!("{make}let i: I64 = 0;\nwhile i < 2 begin\n{take}i = i + 1;\nend\n"),
        "LDX-0020",
    );
    rejects(
        "constructed",
        decls,
        "let s: STR[8] = \"a\";\nlet e: E = E::T(s, s, 1);\n",
        "LDX-0021",
    );
}
