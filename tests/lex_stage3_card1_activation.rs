//! Stage 3 card 1 activation: `None?` must short-circuit Option functions
//! in both a root file and an imported module.

use std::path::PathBuf;
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_logicodex")
}

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(name: &str) -> Self {
        let mut dir = std::env::temp_dir();
        dir.push(format!("lex_stage3_card1_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        Self { dir }
    }

    fn file(&self, name: &str, source: &str) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::write(&path, source).expect("write source");
        path
    }

    fn compile_and_run(&self, root: &PathBuf) -> String {
        let exe = self.dir.join("program");
        let built = Command::new(bin())
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args(["compile", "--emit-ir", "-o"])
            .arg(&exe)
            .arg(root)
            .output()
            .expect("compile Option example");
        assert!(
            built.status.success(),
            "compile failed:\n{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let output = Command::new(&exe).output().expect("run Option example");
        assert!(
            output.status.success(),
            "run failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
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
            "function" => "FUNGSI",
            "public" => "AWAM",
            "begin" => "MULA",
            "end" => "TAMAT",
            "if" => "JIKA",
            "return" => "PULANG",
            "let" => "BINA",
            "match" => "PADAN",
            "Some" => "ADA",
            "None" => "TIADA",
            "import" => "IMPORT",
            "print" => "PAPAR",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

const ROOT_DECLS: &str = "function maybe_typed(x: I64) -> Option<I64> begin\n    if x == 0 begin\n        let result: I64 = None?;\n        return Some(result);\n    end\n    return Some(x);\nend\nfunction maybe_inferred(x: I64) -> Option<I64> begin\n    if x == 0 begin\n        let result = None?;\n        return Some(result);\n    end\n    return Some(x);\nend\n";

#[test]
fn none_question_mark_short_circuits_in_root_file() {
    let p = Project::new("root");
    let root = p.file(
        "main.ldx",
        &format!(
            "{ROOT_DECLS}match maybe_typed(7) begin Some(v) => begin print v; end, None => begin print 0; end end\nmatch maybe_typed(0) begin Some(v) => begin print v; end, None => begin print 0; end end\nmatch maybe_inferred(7) begin Some(v) => begin print v; end, None => begin print 0; end end\nmatch maybe_inferred(0) begin Some(v) => begin print v; end, None => begin print 0; end end\n"
        ),
    );
    assert_eq!(p.compile_and_run(&root), "7\n0\n7\n0\n");

    let p_ms = Project::new("root_malay");
    let root_ms = p_ms.file(
        "main.ldx",
        &malay(&format!(
            "{ROOT_DECLS}match maybe_typed(7) begin Some(v) => begin print v; end, None => begin print 0; end end\nmatch maybe_typed(0) begin Some(v) => begin print v; end, None => begin print 0; end end\nmatch maybe_inferred(7) begin Some(v) => begin print v; end, None => begin print 0; end end\nmatch maybe_inferred(0) begin Some(v) => begin print v; end, None => begin print 0; end end\n"
        )),
    );
    assert_eq!(p_ms.compile_and_run(&root_ms), "7\n0\n7\n0\n");
}

#[test]
fn none_question_mark_short_circuits_in_imported_module() {
    let p = Project::new("module");
    let module = &format!("public function maybe_typed(x: I64) -> Option<I64> begin\n    if x == 0 begin\n        let result: I64 = None?;\n        return Some(result);\n    end\n    return Some(x);\nend\npublic function maybe_inferred(x: I64) -> Option<I64> begin\n    if x == 0 begin\n        let result = None?;\n        return Some(result);\n    end\n    return Some(x);\nend\n");
    p.file("option.ldx", module);
    let root_source = "import option;\nmatch option.maybe_typed(7) begin Some(v) => begin print v; end, None => begin print 0; end end\nmatch option.maybe_typed(0) begin Some(v) => begin print v; end, None => begin print 0; end end\nmatch option.maybe_inferred(7) begin Some(v) => begin print v; end, None => begin print 0; end end\nmatch option.maybe_inferred(0) begin Some(v) => begin print v; end, None => begin print 0; end end\n";
    let root = p.file("main.ldx", root_source);
    assert_eq!(p.compile_and_run(&root), "7\n0\n7\n0\n");

    let p_ms = Project::new("module_malay");
    p_ms.file("option.ldx", &malay(module));
    let root_ms = p_ms.file("main.ldx", &malay(root_source));
    assert_eq!(p_ms.compile_and_run(&root_ms), "7\n0\n7\n0\n");
}

/// The success type of `?` is independent of the type in the function's result.
#[test]
fn question_mark_success_type_may_differ_from_the_function_result() {
    let decls = "public struct P begin\n    x: I64;\n    y: I64;\nend\npublic function some_bool() -> Option<I64> begin\n    let b: Bool = Some(true)?;\n    if b begin\n        return Some(1);\n    end\n    return Some(2);\nend\npublic function some_inferred() -> Option<U8> begin\n    let n = Some(300)?;\n    print n;\n    return Some(2u8);\nend\npublic function some_struct() -> Option<I64> begin\n    let p: P = Some(P(4, 5))?;\n    return Some(p.y);\nend\npublic function none_bool() -> Option<I64> begin\n    let b: Bool = None?;\n    if b begin\n        return Some(1);\n    end\n    return Some(2);\nend\npublic function none_struct() -> Option<I64> begin\n    let p: P = None?;\n    return Some(p.y);\nend\n";
    let show = |call: &str| {
        format!(
            "match {call}() begin Some(v) => begin print v; end, None => begin print 0; end end\n"
        )
    };
    let names = [
        "some_bool",
        "some_inferred",
        "some_struct",
        "none_bool",
        "none_struct",
    ];
    let expected = "1\n300\n2\n5\n0\n0\n";
    let root: String = names.iter().map(|n| show(n)).collect();
    let root = format!("{decls}{root}");
    let importer: String = names.iter().map(|n| show(&format!("option.{n}"))).collect();
    let importer = format!("import option;\n{importer}");
    for (language, source, module, main) in [
        ("en", root.clone(), decls.to_string(), importer.clone()),
        ("ms", malay(&root), malay(decls), malay(&importer)),
    ] {
        let p = Project::new(&format!("success_type_{language}"));
        let alone = p.file("alone.ldx", &source);
        assert_eq!(p.compile_and_run(&alone), expected, "root file, {language}");
        p.file("option.ldx", &module);
        let main = p.file("main.ldx", &main);
        assert_eq!(p.compile_and_run(&main), expected, "module, {language}");
    }
}
