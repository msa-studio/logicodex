//! LEX-HF-9: LLVM recognizes C library functions by name. A Logicodex function
//! with such a name is the program's own code and always runs as written.

use std::process::Command;

const PROGRAM: &str = "\
function sqrt(x: F64) -> F64 begin return x + 1.0; end
function floor(x: F64) -> F64 begin return x * 10.0; end
function pow(x: F64, y: F64) -> F64 begin return x - y; end
function abs(x: I32) -> I32 begin return x + 100i32; end
function labs(x: I64) -> I64 begin return x + 200; end
function strlen(x: I64) -> I64 begin return x + 300; end
function yes(b: Bool) -> I64 begin if b begin return 1; end return 0; end
print yes(sqrt(4.0) == 5.0);
print yes(floor(2.5) == 25.0);
print yes(pow(2.0, 3.0) == 0.0 - 1.0);
print abs(0i32 - 3i32);
print labs(0 - 3);
print strlen(0 - 3);
";

fn malay(source: &str) -> String {
    let words = [
        ("function ", "FUNGSI "),
        (" begin", " MULA"),
        ("end", "TAMAT"),
        ("print ", "PAPAR "),
        ("return ", "PULANG "),
        ("if ", "JIKA "),
    ];
    words
        .iter()
        .fold(source.to_string(), |text, (en, ms)| text.replace(en, ms))
}

#[test]
fn a_function_with_a_c_library_name_runs_as_written() {
    for (name, source) in [("en", PROGRAM.to_string()), ("ms", malay(PROGRAM))] {
        let dir = std::env::temp_dir().join(format!("ldx_hf9_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create test folder");
        let input = dir.join("main.ldx");
        let out = dir.join("main");
        std::fs::write(&input, &source).expect("write program");
        let compiled = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .env_remove("LOGICODEX_LANG")
            .args(["compile".as_ref(), input.as_os_str(), "--emit-ir".as_ref()])
            .args(["-o".as_ref(), out.as_os_str()])
            .output()
            .expect("run compiler");
        assert!(
            compiled.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let ran = Command::new(&out).output().expect("run program");
        assert_eq!(ran.status.code(), Some(0), "{name}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stdout),
            "1\n1\n1\n97\n197\n297\n",
            "{name}"
        );
        // Only `sqrt` is replaced without optimization passes. The attribute
        // protects the other names as soon as passes run.
        let ir = std::fs::read_to_string(dir.join("main.ll")).expect("read IR");
        assert!(ir.contains("nobuiltin"), "{name}: {ir}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
