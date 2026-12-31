//! LEX-BC P0-5 V6: RFC 5.5 exit workloads (V6a), and the fixed-capacity vector
//! with owned text (V6b). Sort and the map are in `lex_stage3_card7a_tools.rs`.
//!
//! Each workload is a module plus a small main in `en/` and `ms/`, built once
//! per language through the normal import path. One run reads every case from
//! stdin and its stdout is compared with an independent Rust model.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[path = "lex_bc_workloads/decoder.inc"]
mod decoder;
#[path = "lex_bc_workloads/diagnostic.inc"]
mod diagnostic;
#[path = "lex_bc_workloads/path.inc"]
mod path;
#[path = "lex_bc_workloads/tokens.inc"]
mod tokens;
#[path = "lex_bc_workloads/vector.inc"]
mod vector;

pub const SEED: u64 = 0x6c64_785f_7636_6121;
pub const GENERATED: usize = 400;

/// SplitMix64.
pub struct Rng(pub u64);

impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }

    pub fn text(&mut self, pieces: &[&str], most: u64) -> String {
        let count = self.below(most + 1);
        (0..count).map(|_| *self.pick(pieces)).collect()
    }
}

/// One input (whole stdin lines) and the output the model expects for it.
pub struct Case {
    pub input: String,
    pub want: String,
}

pub fn check(workload: &str, cases: &[Case]) {
    println!("{workload}: {} cases per language", cases.len());
    for lang in ["en", "ms"] {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/lex_bc_workloads")
            .join(lang);
        let dir =
            std::env::temp_dir().join(format!("ldx_v6a_{workload}_{lang}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test folder");
        for name in [format!("{workload}.ldx"), format!("{workload}_main.ldx")] {
            std::fs::copy(source.join(&name), dir.join(&name))
                .unwrap_or_else(|e| panic!("{lang}/{name}: {e}"));
        }
        let program = dir.join("program");
        let compiled = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .env("LOGICODEX_LANG", lang)
            .arg("compile")
            .arg(dir.join(format!("{workload}_main.ldx")))
            .arg("-o")
            .arg(&program)
            .output()
            .expect("run compiler");
        assert!(
            compiled.status.success(),
            "{lang}/{workload} does not compile:\n{}{}",
            String::from_utf8_lossy(&compiled.stdout),
            String::from_utf8_lossy(&compiled.stderr)
        );

        let mut child = Command::new(&program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run program");
        let mut stdin = child.stdin.take().expect("stdin pipe");
        let input: String = cases.iter().map(|case| case.input.as_str()).collect();
        let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
        let ran = child.wait_with_output().expect("wait program");
        let written = writer.join().expect("writer thread");

        let mut rest: &[u8] = &ran.stdout;
        for (index, case) in cases.iter().enumerate() {
            let Some(after) = rest.strip_prefix(case.want.as_bytes()) else {
                let got = String::from_utf8_lossy(&rest[..rest.len().min(case.want.len() + 80)]);
                panic!(
                    "{lang}/{workload} case {index}\ninput: {:?}\nwant: {:?}\ngot:  {got:?}\nexit: {:?}\nstderr: {}",
                    case.input,
                    case.want,
                    ran.status.code(),
                    String::from_utf8_lossy(&ran.stderr)
                );
            };
            rest = after;
        }
        assert!(rest.is_empty(), "{lang}/{workload}: extra output {rest:?}");
        assert_eq!(ran.status.code(), Some(0), "{lang}/{workload}");
        assert!(ran.stderr.is_empty(), "{lang}/{workload}: {:?}", ran.stderr);
        written.expect("write stdin");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
