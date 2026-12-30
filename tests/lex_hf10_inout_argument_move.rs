//! LEX-HF-10: an `inout` argument must still be owned when the call starts. A
//! later argument of the same call cannot move it: `f(a, eat(a))`.

use std::process::Command;

const TYPES: &str = "\
struct K begin t: STR[8]; end
struct B begin k: K; end
function eat(SINK k: K) -> I64 begin return 1; end
function put(INOUT b: B, SINK k: K) -> I64 begin b.k = k; return 1; end
function size(INOUT a: K, k: I64) -> I64 begin return text_len(a.t); end
function any<T>(INOUT a: T, k: I64) -> I64 begin return k; end
function take(INOUT a: K, k: I64) -> K begin
    let n: K = K(\"new\");
    return replace(a, n);
end
let a: K = K(\"abc\");
let b: B = B(K(\"x\"));
";

/// Diagnostic codes, or the output of the program.
fn outcome(case: &str, body: &str, malay: bool) -> Result<String, Vec<String>> {
    let mut source = format!("{TYPES}{body}\n");
    if malay {
        for (en, ms) in [
            ("struct ", "BENTUK "),
            ("function ", "FUNGSI "),
            ("INOUT ", "UBAH "),
            (" begin", " MULA"),
            ("end", "TAMAT"),
            ("return ", "PULANG "),
            ("replace(", "ganti("),
            ("print ", "PAPAR "),
        ] {
            source = source.replace(en, ms);
        }
    }
    let dir = std::env::temp_dir().join(format!("ldx_hf10_{case}_{malay}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create test folder");
    let input = dir.join("main.ldx");
    let out = dir.join("main");
    std::fs::write(&input, source).expect("write program");
    let compiled = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env_remove("LOGICODEX_LANG")
        .arg("compile")
        .arg(&input)
        .arg("-o")
        .arg(&out)
        .output()
        .expect("run compiler");
    let result = if compiled.status.success() {
        let ran = Command::new(&out).output().expect("run program");
        assert_eq!(ran.status.code(), Some(0), "{case}");
        Ok(String::from_utf8_lossy(&ran.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&compiled.stderr)
            .lines()
            .filter_map(|line| line.strip_prefix("code: "))
            .map(str::to_string)
            .collect())
    };
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[test]
fn a_later_argument_cannot_move_an_inout_argument() {
    for (case, body) in [
        ("call", "print size(a, eat(a));"),
        ("two_owners", "let c: K = take(a, put(b, a));"),
        ("branch", "if true begin print size(a, eat(a)); end"),
        ("generic", "print any(a, eat(a));"),
        (
            "function_value",
            "let g: FN(INOUT K, I64) -> I64 = size; print g(a, eat(a));",
        ),
        // Already rejected before; still exactly one error.
        ("moved_before", "print eat(a); print size(a, 1);"),
    ] {
        for malay in [false, true] {
            assert_eq!(
                outcome(case, body, malay),
                Err(vec!["LDX-0021".to_string()]),
                "{case}, Malay: {malay}"
            );
        }
    }
}

#[test]
fn an_inout_argument_that_stays_owned_is_accepted() {
    let body = "\
print size(a, size(a, 1));
print size(a, text_len(a.t));
print size(a, eat(K(\"z\")));
print eat(a);
a = K(\"four\");
print size(a, 1);";
    for malay in [false, true] {
        assert_eq!(
            outcome("valid", body, malay),
            Ok("3\n3\n3\n1\n4\n".to_string())
        );
    }
}
