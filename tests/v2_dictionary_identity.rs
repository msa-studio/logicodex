//! PR-09: embedded default dictionary (DIC-1) and V2 identity harness (V2-1).
//!
//! CLI pins for dictionary loading: the default dictionary is built into the
//! compiler, and `--dict` still overrides it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_logicodex")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_v2_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn check_in(cwd: &Path, args: &[&Path]) -> Output {
    Command::new(bin())
        .arg("check")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("spawn logicodex check")
}

/// A dictionary identical to the shipped one except that LET also answers to
/// `CIPTA`; used to prove `--dict` selects the lexicon actually in effect.
fn custom_dictionary(dir: &Path) -> PathBuf {
    let shipped = std::fs::read_to_string(repo_root().join("dict/core_map.json"))
        .expect("read shipped dictionary");
    let patched = shipped.replacen("\"primary_ms\": \"BINA\"", "\"primary_ms\": \"CIPTA\"", 1);
    assert_ne!(shipped, patched, "LET primary_ms marker must exist");
    let path = dir.join("custom_map.json");
    std::fs::write(&path, patched).expect("write custom dictionary");
    path
}

#[test]
fn default_dictionary_works_from_repo_root() {
    let dir = scratch_dir("root_default");
    let src = dir.join("a.ldx");
    std::fs::write(&src, "BINA x: I32 = 1;\nPAPAR x;\n").unwrap();
    let out = check_in(&repo_root(), &[&src]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn explicit_dict_override_selects_the_given_lexicon() {
    let dir = scratch_dir("override");
    let dict = custom_dictionary(&dir);
    let src = dir.join("custom.ldx");
    std::fs::write(&src, "CIPTA x: I32 = 1;\nPAPAR x;\n").unwrap();

    let with_override = check_in(&dir, &[&src, Path::new("--dict"), &dict]);
    assert!(
        with_override.status.success(),
        "{}",
        String::from_utf8_lossy(&with_override.stderr)
    );

    let with_default = check_in(&repo_root(), &[&src]);
    assert!(
        !with_default.status.success(),
        "CIPTA must be unknown under the default dictionary"
    );
}

#[test]
fn explicit_dict_path_works_from_another_directory() {
    let dir = scratch_dir("other_cwd_explicit");
    let src = dir.join("a.ldx");
    std::fs::write(&src, "BINA x: I32 = 1;\nPAPAR x;\n").unwrap();
    let dict = repo_root().join("dict/core_map.json");
    let out = check_in(&dir, &[&src, Path::new("--dict"), &dict]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn missing_explicit_dict_is_an_error() {
    let dir = scratch_dir("missing_dict");
    let src = dir.join("a.ldx");
    std::fs::write(&src, "BINA x: I32 = 1;\n").unwrap();
    let missing = dir.join("nope.json");
    let out = check_in(&dir, &[&src, Path::new("--dict"), &missing]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("nope.json"));
}

#[test]
fn embedded_default_dictionary_works_from_another_directory() {
    let dir = scratch_dir("other_cwd_default");
    let src = dir.join("a.ldx");
    std::fs::write(&src, "BINA x: I32 = 1;\nPAPAR x;\n").unwrap();
    let out = check_in(&dir, &[&src]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn embedded_dictionary_matches_shipped_file_token_for_token() {
    let dir = scratch_dir("embedded_identity");
    let src = dir.join("a.ldx");
    std::fs::write(
        &src,
        "FUNGSI f(a: I64) -> I64 MULA PULANG a + 1; TAMAT\nBINA t: TEKS[8] = \"x\";\nPAPAR teks_panjang(t);\n",
    )
    .unwrap();
    let tokens = |extra: &[&Path]| {
        let out = Command::new(bin())
            .arg("tokens")
            .arg(&src)
            .args(extra)
            .current_dir(&dir)
            .output()
            .expect("spawn logicodex tokens");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let shipped = repo_root().join("dict/core_map.json");
    let embedded = tokens(&[]);
    assert!(!embedded.is_empty());
    assert_eq!(embedded, tokens(&[Path::new("--dict"), &shipped]));
}
