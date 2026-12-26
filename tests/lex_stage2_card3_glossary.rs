//! LEX-BC Stage 2 Card 3: Malay glossary and ordinary names.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ldx_card3_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        Self { dir }
    }

    fn write(&self, name: &str, source: &str) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::write(&path, source).expect("write source");
        path
    }

    fn compile_and_run(&self, root: &Path) -> String {
        let compile = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["compile", root.to_str().unwrap()])
            .output()
            .expect("compile project");
        assert!(
            compile.status.success(),
            "compile failed:\n{}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let run = Command::new(root.with_extension(""))
            .output()
            .expect("run project");
        assert!(
            run.status.success(),
            "run failed:\n{}",
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8_lossy(&run.stdout).into_owned()
    }
}

const EN_MODULE: &str = r#"
public function divide(a: I64, b: I64) -> Result<I64, I64> begin
    if b == 0 begin
        return Err(1);
    end else begin
        return Ok(a / b);
    end
end
"#;

const EN_ROOT: &str = r#"
import ops;
match ops.divide(12, 4) begin
    Ok(n) => begin print n; end,
    Err(e) => begin print e; end
end
let maybe: Option<I64> = Some(5);
match maybe begin
    Some(n) => begin print n; end,
    None => begin print 0; end
end
let read: I64 = 1;
let buffer: I64 = 2;
let c: I64 = 3;
let result: I64 = 4;
print read;
print buffer;
print c;
print result;
"#;

const MS_MODULE: &str = r#"
AWAM FUNGSI bahagi(a: I64, b: I64) -> Result<I64, I64> MULA
    JIKA b == 0 MULA
        PULANG RALAT(1);
    TAMAT SEBALIKNYA MULA
        PULANG JADI(a / b);
    TAMAT
TAMAT
"#;

const MS_ROOT: &str = r#"
GUNA ops;
PADAN ops.bahagi(12, 4) MULA
    JADI(n) => MULA PAPAR n; TAMAT,
    RALAT(e) => MULA PAPAR e; TAMAT
TAMAT
BINA maybe: Option<I64> = ADA(5);
PADAN maybe MULA
    ADA(n) => MULA PAPAR n; TAMAT,
    TIADA => MULA PAPAR 0; TAMAT
TAMAT
BINA read: I64 = 1;
BINA buffer: I64 = 2;
BINA c: I64 = 3;
BINA result: I64 = 4;
PAPAR read;
PAPAR buffer;
PAPAR c;
PAPAR result;
"#;

#[test]
fn english_and_malay_glossary_twins_match_in_root_and_imported_module() {
    let en = Project::new("english");
    let en_root = en.write("main.ldx", EN_ROOT);
    en.write("ops.ldx", EN_MODULE);
    let ms = Project::new("malay");
    let ms_root = ms.write("main.ldx", MS_ROOT);
    ms.write("ops.ldx", MS_MODULE);

    let expected = "3\n5\n1\n2\n3\n4\n";
    assert_eq!(en.compile_and_run(&en_root), expected);
    assert_eq!(ms.compile_and_run(&ms_root), expected);
}

/// `result` is a name, and still the type before `<` and the path before `::`.
#[test]
fn lower_case_result_keeps_its_type_role() {
    let project = Project::new("lower_result");
    let module = "public function half(n: I64) -> result<I64, I64> begin\n    if n == 0 begin return result::Err(1); end\n    return result::Ok(n / 2);\nend\n";
    project.write("ops.ldx", module);
    let root = project.write(
        "main.ldx",
        "import ops;\nlet result: result<I64, I64> = ops.half(8);\nmatch result begin\n    ok(v) => begin print v; end,\n    err(e) => begin print e; end\nend\n",
    );
    assert_eq!(project.compile_and_run(&root), "4\n");
}
