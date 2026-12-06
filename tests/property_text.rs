//! Stage B PR-25 (A25-1 property tests): `text_*` operation sequences run
//! natively and compared byte-for-byte with a Rust reference model.
//!
//! At least 16 generated sequences are batched into each program. After every
//! step the program prints the text, `text_len` and `text_scalar_count`. The
//! harness checks: length <= capacity, stdout is valid UTF-8, and stdout equals
//! the model. A step that must fail is placed last; the harness then asserts
//! exit code 70 and the runtime id on stderr. A mismatch prints the seed, the
//! batch index and the full source (Q25-1) and is reported under Q25-7.

#[path = "support/mod.inc"]
mod support;

use std::fs;
use std::process::Command;
use support::{main_wrap, property_cases, property_seed, text_sequence, Rng};

const SEQUENCES_PER_PROGRAM: usize = 16;

fn linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

#[test]
fn generated_text_sequences_match_the_reference_model() {
    if !linux_x86_64() {
        return;
    }
    let (seed, cases) = (property_seed(), property_cases());
    let programs = cases.div_ceil(SEQUENCES_PER_PROGRAM);
    let (mut failing, mut sequences) = (0usize, 0usize);
    for index in 0..programs {
        let mut rng = Rng::for_case(seed, index);
        // Alternate so both outcomes occur in every configured run.
        let fail_last = index % 2 == 1;
        let mut body = String::new();
        let mut expected: Vec<u8> = Vec::new();
        let mut failure = None;
        let mut shape: Vec<(usize, usize)> = Vec::new();
        for k in 0..SEQUENCES_PER_PROGRAM {
            let steps = rng.range(2, 6);
            let last = k + 1 == SEQUENCES_PER_PROGRAM;
            let seq = text_sequence(&mut rng, k, steps, fail_last && last);
            shape.push((seq.capacity, seq.observations));
            body.push_str(&seq.source);
            expected.extend_from_slice(&seq.stdout);
            failure = seq.failure;
            sequences += 1;
        }
        let source = main_wrap(&body);
        let context = |what: &str| format!("{what}\nseed={seed} program={index}\n{source}");

        let dir = std::env::temp_dir().join(format!(
            "logicodex_prop_text_{seed}_{index}_{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create scratch dir");
        let path = dir.join("main.ldx");
        fs::write(&path, &source).expect("write source");
        let compile = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["compile", "--emit-ir"])
            .arg(&path)
            .output()
            .expect("run logicodex compile");
        assert!(
            compile.status.success(),
            "{}",
            context(&format!(
                "compile failed: {}{}",
                String::from_utf8_lossy(&compile.stdout),
                String::from_utf8_lossy(&compile.stderr)
            ))
        );
        let run = Command::new(dir.join("main"))
            .output()
            .expect("run program");
        let _ = fs::remove_dir_all(&dir);

        assert!(
            std::str::from_utf8(&run.stdout).is_ok(),
            "{}",
            context("stdout is not valid UTF-8")
        );
        assert_eq!(
            run.stdout,
            expected,
            "{}",
            context("stdout differs from the reference model")
        );
        // Independent of the model: every printed length is <= its capacity
        // and equals the printed text's byte length.
        let lines: Vec<&[u8]> = run.stdout.split(|b| *b == b'\n').collect();
        let mut at = 0;
        for (cap, observations) in &shape {
            for _ in 0..*observations {
                let text_len = lines[at].len();
                let printed: usize = String::from_utf8_lossy(lines[at + 1])
                    .parse()
                    .expect("length line");
                assert!(printed <= *cap, "{}", context("length exceeds capacity"));
                assert_eq!(printed, text_len, "{}", context("length != text bytes"));
                at += 3;
            }
        }
        match failure {
            None => {
                assert_eq!(run.status.code(), Some(0), "{}", context("exit code"));
                assert!(run.stderr.is_empty(), "{}", context("stderr not empty"));
            }
            Some(kind) => {
                failing += 1;
                assert_eq!(run.status.code(), Some(70), "{}", context("exit code"));
                assert_eq!(
                    String::from_utf8_lossy(&run.stderr),
                    format!("logicodex-rt:{}\n", kind as u32),
                    "{}",
                    context("runtime id")
                );
            }
        }
    }
    assert!(sequences >= cases, "fewer sequences than cases");
    assert!(
        failing > 0 && failing < programs,
        "vacuous run: failing={failing} of programs={programs}"
    );
    println!(
        "property_text: seed={seed} sequences={sequences} programs={programs} failing={failing}"
    );
}
