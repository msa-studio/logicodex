//! OPT-1 card O1: guard for the LLVM promises the source builder writes.
//!
//! The fenced manifest in `docs/architecture/llvm-promises.md` (section 8) lists
//! each written promise by class and file. `scan_promises` counts the same tokens
//! in `src/codegen.rs` and `src/codegen/**` (without `tests.rs`). The guard fails
//! both ways: a site with no manifest entry, and an entry with no site.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// `(class, file)` -> count.
type Counts = BTreeMap<(String, String), usize>;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Parse the first fenced `text` block after the section 8 heading.
fn parse_manifest(doc: &str) -> Counts {
    let section = doc
        .split("\n## 8.")
        .nth(1)
        .expect("llvm-promises.md has no section 8");
    let block = section
        .split("```text\n")
        .nth(1)
        .and_then(|rest| rest.split("\n```").next())
        .expect("section 8 has no fenced manifest block");
    let mut counts = Counts::new();
    for line in block.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        assert!(cols.len() == 4, "bad manifest line: {line}");
        let count: usize = cols[2].parse().expect("manifest count");
        counts.insert((cols[0].to_string(), cols[1].to_string()), count);
    }
    counts
}

/// Count the written promises under `root`. Not implemented yet (RED).
fn scan_promises(_root: &Path) -> Counts {
    Counts::new()
}

/// Differences between manifest and scan; empty means equal.
fn compare(manifest: &Counts, scan: &Counts) -> Vec<String> {
    let mut out = Vec::new();
    let keys: std::collections::BTreeSet<_> = manifest.keys().chain(scan.keys()).collect();
    for key in keys {
        let want = manifest.get(key).copied();
        let got = scan.get(key).copied();
        // `zero_sites` with no scan entry means zero, which is the manifest value.
        if key.0 == "zero_sites" && want == Some(0) && got.is_none() {
            continue;
        }
        if want != got {
            out.push(format!(
                "{} | {}: manifest {:?}, source {:?}",
                key.0, key.1, want, got
            ));
        }
    }
    out
}

fn manifest() -> Counts {
    let doc = fs::read_to_string(repo_root().join("docs/architecture/llvm-promises.md"))
        .expect("read llvm-promises.md");
    parse_manifest(&doc)
}

#[test]
fn guard_live_tree_matches_manifest() {
    let diffs = compare(&manifest(), &scan_promises(&repo_root()));
    assert!(
        diffs.is_empty(),
        "promise guard: add a table row and a manifest entry, or remove the promise:\n{}",
        diffs.join("\n")
    );
}

#[test]
fn guard_self_test_red_then_green() {
    let tmp = std::env::temp_dir().join(format!("o1-guard-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("src")).unwrap();
    fs::copy(repo_root().join("src/codegen.rs"), tmp.join("src/codegen.rs")).unwrap();
    copy_dir(&repo_root().join("src/codegen"), &tmp.join("src/codegen"));

    // GREEN: an untouched copy matches.
    let green = compare(&manifest(), &scan_promises(&tmp));
    assert!(green.is_empty(), "pristine copy must match:\n{}", green.join("\n"));

    // RED: one injected build_in_bounds_gep in text.rs is an unlisted promise.
    let text = tmp.join("src/codegen/text.rs");
    let mut src = fs::read_to_string(&text).unwrap();
    src.push_str("\nfn injected_promise() { let _ = b.build_in_bounds_gep(t, p, &[], \"x\"); }\n");
    fs::write(&text, src).unwrap();
    let red = compare(&manifest(), &scan_promises(&tmp));
    let _ = fs::remove_dir_all(&tmp);
    assert!(
        red.iter().any(|d| d.starts_with("inbounds | text.rs")),
        "injected build_in_bounds_gep must be reported, got: {red:?}"
    );
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}
