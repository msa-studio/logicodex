//! LEX-BC Stage 2 Card 4: `0x1F`, `1_000`, `'a'` and `else if`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use logicodex::ast::{Expr, Program, Stmt, Type};
use logicodex::hir::{LoweringContext, SymbolTable, TestSelection};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::module_loader::load_graph;
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::types::TypeRegistry;

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ldx_card4lit_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        Self { dir }
    }

    fn write(&self, name: &str, source: &str) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::write(&path, source).expect("write source");
        path
    }

    fn compile(&self, source: &str) -> Output {
        let root = self.write("main.ldx", source);
        Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .arg("compile")
            .arg(root)
            .output()
            .expect("compile project")
    }

    fn run(&self, source: &str) -> String {
        let compile = self.compile(source);
        assert!(
            compile.status.success(),
            "compile failed:\n{}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let run = Command::new(self.dir.join("main"))
            .output()
            .expect("run project");
        assert!(run.status.success(), "run failed");
        String::from_utf8_lossy(&run.stdout).into_owned()
    }

    fn rejected(&self, source: &str) -> String {
        let output = self.compile(source);
        assert!(!output.status.success(), "accepted: {source}");
        String::from_utf8_lossy(&output.stderr).into_owned()
    }
}

fn parse(source: &str) -> Program {
    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("lex");
    Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse")
}

// Literals -------------------------------------------------------------------

#[test]
fn hex_underscore_and_character_literals_have_their_values() {
    let project = Project::new("values");
    let out = project.run(
        "print 0x1F;\nprint 0x1f;\nprint 1_000;\nprint 1_000_000;\nlet c: U8 = 'a';\nprint c;\nprint ' ';\nprint '\"';\nprint '#';\n",
    );
    assert_eq!(out, "31\n31\n1000\n1000000\n97\n32\n34\n35\n");
}

#[test]
fn character_literal_is_a_u8() {
    let program = parse("print 'a';\n");
    let Some(Stmt::Print { value, .. }) = program.statements.first() else {
        panic!("expected print: {program:?}");
    };
    assert_eq!(
        value,
        &Expr::TypedInteger {
            value: 97,
            ty: Type::U8
        }
    );
}

#[test]
fn typed_suffix_and_i64_min_accept_the_new_spellings() {
    let project = Project::new("suffix_min");
    let out = project.run(
        "let a: I32 = 1_000i32;\nprint a;\nprint -9_223_372_036_854_775_808;\nprint -0x8000000000000000;\nprint 0x7FFFFFFFFFFFFFFF;\n",
    );
    assert_eq!(
        out,
        "1000\n-9223372036854775808\n-9223372036854775808\n9223372036854775807\n"
    );
}

#[test]
fn type_lengths_and_match_patterns_read_the_same_value() {
    let project = Project::new("consumers");
    let out = project.run(
        "let xs: [I64; 0x3] = [1, 2, 3];\nprint xs[0x2];\nlet ys: [I64; 0_2] = [4, 5];\nprint ys[1];\nlet s: STR[0x1_0] = \"sixteen\";\nprint s;\nlet n: I64 = 31;\nmatch n begin\n    0x1F => begin print 1; end,\n    _ => begin print 0; end\nend\nlet m: I64 = 1000;\nmatch m begin\n    1_000 => begin print 2; end,\n    _ => begin print 0; end\nend\n",
    );
    assert_eq!(out, "3\n5\nsixteen\n1\n2\n");
}

#[test]
fn service_port_and_hardware_address_read_the_same_value() {
    let program = parse("service S begin port: 0x1F90, handler: h end\n");
    let Some(Stmt::Service { port, .. }) = program.statements.first() else {
        panic!("expected service: {program:?}");
    };
    assert_eq!(*port, 8080);

    let program = parse("hw led: U32 = addr 0x4002_0000;\n");
    let Some(Stmt::HardwareDecl { address, .. }) = program.statements.first() else {
        panic!("expected hardware declaration: {program:?}");
    };
    assert_eq!(address, &Expr::AddressOfLiteral(0x4002_0000));
}

#[test]
fn malformed_literals_are_rejected() {
    let project = Project::new("malformed");
    for literal in [
        "'ab'", "''", "'é'", "'a", "0x", "0x_1", "0x1G", "0x1_", "0x1__F", "1__0", "1_", "1_000_",
        "1_.5", "1_000.5",
    ] {
        let stderr = project.rejected(&format!("print {literal};\n"));
        assert!(
            stderr.contains("unexpected character"),
            "`{literal}`:\n{stderr}"
        );
    }
}

#[test]
fn out_of_range_literals_keep_the_existing_range_errors() {
    let project = Project::new("range");
    let first_line = |stderr: String| {
        stderr
            .lines()
            .find(|line| line.contains("U8"))
            .unwrap_or_else(|| panic!("no U8 range error:\n{stderr}"))
            .to_string()
    };
    let hex = first_line(project.rejected("let b: U8 = 0x1FF;\n"));
    let decimal = first_line(project.rejected("let b: U8 = 511;\n"));
    assert_eq!(hex, decimal);

    for literal in ["0x8000000000000000", "0x1_0000_0000_0000_0000"] {
        let stderr = project.rejected(&format!("print {literal};\n"));
        assert!(stderr.contains(literal), "`{literal}`:\n{stderr}");
    }
}

// else if --------------------------------------------------------------------

/// Every later condition is also true for the earlier inputs, so a second
/// branch would show up in the output.
const EN_GRADES: &str = "
public function grade(n: I64) -> I64 begin
    if n >= 90 begin
        print 1;
    end else if n >= 80 begin
        print 2;
    end else if n >= 70 begin
        print 3;
    end else if n >= 60 begin
        print 4;
    end else begin
        print 5;
    end
    return 0;
end
public function sign(n: I64) -> I64 begin
    if n > 0 begin
        print 1;
    end else if n > -10 begin
        print 2;
    end
    return 0;
end
";

const MS_GRADES: &str = "
AWAM FUNGSI grade(n: I64) -> I64 MULA
    JIKA n >= 90 MAKA MULA
        PAPAR 1;
    TAMAT MELAINKAN JIKA n >= 80 MAKA MULA
        PAPAR 2;
    TAMAT SEBALIKNYA JIKA n >= 70 MULA
        PAPAR 3;
    TAMAT
    MELAINKAN JIKA n >= 60 MULA
        PAPAR 4;
    TAMAT SEBALIKNYA MULA
        PAPAR 5;
    TAMAT
    PULANG 0;
TAMAT
AWAM FUNGSI sign(n: I64) -> I64 MULA
    JIKA n > 0 MULA
        PAPAR 1;
    TAMAT SEBALIKNYA JIKA n > -10 MULA
        PAPAR 2;
    TAMAT
    PULANG 0;
TAMAT
";

const CALLS: [&str; 8] = [
    "grade(95)",
    "grade(85)",
    "grade(75)",
    "grade(65)",
    "grade(5)",
    "sign(3)",
    "sign(-3)",
    "sign(-30)",
];
const EXPECTED: &str = "1\n2\n3\n4\n5\n1\n2\n";

fn calls(binding: &str, prefix: &str) -> String {
    CALLS
        .iter()
        .enumerate()
        .map(|(i, call)| format!("{binding} r{i}: I64 = {prefix}{call};\n"))
        .collect()
}

#[test]
fn else_if_takes_exactly_one_branch_in_the_root_file() {
    let en = Project::new("root_en");
    assert_eq!(
        en.run(&format!("{EN_GRADES}{}", calls("let", ""))),
        EXPECTED
    );
    let ms = Project::new("root_ms");
    assert_eq!(
        ms.run(&format!("{MS_GRADES}{}", calls("BINA", ""))),
        EXPECTED
    );
}

#[test]
fn else_if_takes_exactly_one_branch_in_an_imported_module() {
    let en = Project::new("module_en");
    en.write("ops.ldx", EN_GRADES);
    assert_eq!(
        en.run(&format!("import ops;\n{}", calls("let", "ops."))),
        EXPECTED
    );
    let ms = Project::new("module_ms");
    ms.write("ops.ldx", MS_GRADES);
    assert_eq!(
        ms.run(&format!("GUNA ops;\n{}", calls("BINA", "ops."))),
        EXPECTED
    );
}

#[test]
fn else_if_chain_is_bounded_like_the_nested_form() {
    let chain = |links: usize| {
        let mut source = String::from("let n: I64 = 0;\nif n == 1 begin print 1; end");
        for _ in 0..links {
            source.push_str(" else if n == 1 begin print 1; end");
        }
        source.push_str(" else begin print 2; end\n");
        source
    };
    let project = Project::new("depth");
    assert_eq!(project.run(&chain(100)), "2\n");
    let stderr = project.rejected(&chain(5_000));
    assert!(stderr.to_lowercase().contains("nest"), "{stderr}");
}

// HIR equivalence ------------------------------------------------------------

/// The two forms keep every shared token at the same line and column, so the
/// HIR, spans included, must be identical.
fn forms(else_word: &str, if_word: &str, begin: &str, end: &str) -> (String, String) {
    let blank = " ".repeat(begin.len());
    let build = |open: &str, close: &str| {
        format!(
            "public function pick(n: I64) -> I64 {begin}\n\
             {if_word} n == 1 {begin}\n    return 1;\n\
             {end} {else_word} {open} {if_word} n == 2 {begin}\n    return 2;\n\
             {end} {else_word} {open} {if_word} n == 3 {begin}\n    return 3;\n\
             {end} {else_word} {begin}\n    return 4;\n\
             {end}\n\
             {close} {close}\n\
             return 0;\n\
             {end}\n"
        )
    };
    (build(&blank, &" ".repeat(end.len())), build(begin, end))
}

fn all_forms() -> [(String, String); 3] {
    [
        forms("else", "if", "begin", "end"),
        forms("MELAINKAN", "JIKA", "MULA", "TAMAT"),
        forms("SEBALIKNYA", "JIKA", "MULA", "TAMAT"),
    ]
}

fn hir(dir: &Path, root: &str, module: Option<&str>) -> String {
    let root_path = dir.join("main.ldx");
    std::fs::write(&root_path, root).expect("write root");
    if let Some(module) = module {
        std::fs::write(dir.join("ops.ldx"), module).expect("write module");
    }
    let graph = load_graph(&root_path, &|source, _| Ok(parse(source))).expect("load graph");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut lowering = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let lowered = lowering
        .lower_module_graph(graph, TestSelection::All)
        .expect("lower to HIR");
    format!("{:?}", lowered.module)
}

#[test]
fn else_if_lowers_to_the_same_hir_as_the_nested_form() {
    let project = Project::new("hir");
    for (chained, nested) in all_forms() {
        assert_ne!(chained, nested);
        assert_eq!(
            hir(&project.dir, &chained, None),
            hir(&project.dir, &nested, None),
            "root:\n{chained}"
        );
        assert_eq!(
            hir(&project.dir, "import ops;\n", Some(&chained)),
            hir(&project.dir, "import ops;\n", Some(&nested)),
            "module:\n{chained}"
        );
    }
}
