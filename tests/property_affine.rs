//! Stage B PR-25 (A25-1 property tests): affine soundness, gate only.
//!
//! The generator's model labels each program `Uam` (use after a possible move)
//! or `Clean`. Every `Uam` program must be rejected with the affine
//! use-after-move code (soundness, 100%); every `Clean` program must be
//! accepted. No codegen runs here. A failure prints the seed, the case index
//! and the full source (Q25-1) and is reported under Q25-7.

#[path = "support/ldx_categories.inc"]
mod ldx;

#[path = "support/mod.inc"]
mod support;

use std::fs;
use std::process::Command;
use support::{affine_program, property_cases, property_seed, Label, Rng};

/// `check` result: (success, rendered output).
fn check(name: &str, source: &str) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!(
        "logicodex_prop_affine_{name}_{}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("check")
        .arg(&path)
        .output()
        .expect("run logicodex check");
    let _ = fs::remove_dir_all(&dir);
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    (output.status.success(), text)
}

#[test]
fn generated_affine_programs_match_the_model() {
    let (seed, cases) = (property_seed(), property_cases());
    let (mut uam, mut clean) = (0usize, 0usize);
    for index in 0..cases {
        let mut rng = Rng::for_case(seed, index);
        let program = affine_program(&mut rng);
        let (ok, out) = check(&format!("{seed}_{index}"), &program.source);
        match program.label {
            Label::Uam => {
                uam += 1;
                assert!(
                    !ok && (out.contains("code: UseAfterMove")
                        || out.contains("code: MoveFromMaybeMovedValue")),
                    "UAM program not rejected with the affine code\nseed={seed} case={index}\n{out}\n{}",
                    program.source
                );
            }
            Label::Clean => {
                clean += 1;
                assert!(
                    ok,
                    "CLEAN program falsely rejected\nseed={seed} case={index}\n{out}\n{}",
                    program.source
                );
            }
        }
    }
    println!("property_affine: seed={seed} cases={cases} uam={uam} clean={clean}");
    assert_eq!(uam + clean, cases, "every case was classified");
    assert!(uam > 0 && clean > 0, "vacuous run: uam={uam} clean={clean}");
}
