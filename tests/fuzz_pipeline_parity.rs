//! PR-24 D24-5.5: the fuzz pipeline composition must agree with production.
//!
//! `fuzz/src/pipeline.rs` is included here as a source file (no dependency on
//! the fuzz crate), so this test and the fuzz targets exercise one source. For
//! every no-import seed (the same generated seed set `fuzz/seed-corpus.sh` builds:
//! examples, test fixtures and committed `fuzz/regressions/**` inputs), the
//! pipeline's `check` verdict must equal the exit status of
//! `logicodex check <file>` run without `--grant` and without a manifest.

#[allow(dead_code)]
#[path = "../fuzz/src/pipeline.rs"]
mod pipeline;

use std::path::{Path, PathBuf};
use std::process::Command;

const MAX_SEED_BYTES: u64 = 4096;

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("ldx")
            && std::fs::metadata(&path).map_or(false, |m| m.len() <= MAX_SEED_BYTES)
        {
            out.push(path);
        }
    }
}

fn seeds() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    collect(&root.join("examples"), &mut files);
    collect(&root.join("tests/fixtures"), &mut files);
    collect(&root.join("fuzz/regressions"), &mut files);
    files.sort();
    files.dedup();
    files
}

#[test]
fn pipeline_check_matches_binary_check_on_seeds() {
    let scratch = std::env::temp_dir().join(format!("ldx_fuzz_parity_{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("mkdir scratch");
    let (mut compared, mut skipped) = (0usize, 0usize);
    let mut mismatches = Vec::new();
    for seed in seeds() {
        let Ok(source) = std::fs::read_to_string(&seed) else {
            continue; // not valid UTF-8: the fuzz targets return early as well
        };
        if let Ok(program) = pipeline::parse(&source) {
            if !logicodex::module_loader::imports_of(&program).is_empty() {
                skipped += 1;
                continue;
            }
        }
        let file = scratch.join("seed.ldx");
        std::fs::write(&file, &source).expect("write seed");
        let status = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .arg("check")
            .arg(&file)
            .current_dir(&scratch)
            .output()
            .expect("run logicodex check")
            .status;
        let binary_ok = status.success();
        let pipeline_ok = pipeline::check(&source).is_ok();
        compared += 1;
        if binary_ok != pipeline_ok {
            mismatches.push(format!(
                "{}: binary_ok={binary_ok} pipeline_ok={pipeline_ok}",
                seed.display()
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(compared > 0, "no seeds compared");
    println!("parity: compared={compared} skipped_imports={skipped}");
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
