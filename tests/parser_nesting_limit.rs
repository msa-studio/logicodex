//! PR-24 D24-6.1: the parser rejects nesting deeper than `MAX_NESTING_DEPTH`
//! (128) with `parser.nesting_too_deep` instead of overflowing the stack.
//!
//! Every case runs through the binary: cargo test threads have a 2 MB stack,
//! the compiler's main thread 8 MB, so an in-thread test would not match
//! production behaviour.
//!
//! Depth counts generated nested constructs (parentheses, unary operators, IF
//! blocks): exactly 128 are accepted and 129 are rejected.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::path::PathBuf;
use std::process::{Command, Output};

const ACCEPTED: usize = 128;
const REJECTED: usize = 129;
const PROBE: usize = 2000;
const EN_MESSAGE: &str = "Nesting depth exceeds the limit of 128.";
const MS_MESSAGE: &str = "Kedalaman bersarang melebihi had 128.";

#[derive(Clone, Copy)]
enum Shape {
    Parens,
    Unary,
    IfBlocks,
}

const SHAPES: [Shape; 3] = [Shape::Parens, Shape::Unary, Shape::IfBlocks];

fn keywords(english: bool) -> (&'static str, &'static str, &'static str, &'static str) {
    if english {
        ("IF", "BEGIN", "END", "FUNCTION")
    } else {
        ("JIKA", "MULA", "TAMAT", "FUNGSI")
    }
}

fn program(shape: Shape, depth: usize, english: bool) -> String {
    let (kw_if, kw_start, kw_end, kw_fn) = keywords(english);
    let (kw_let, kw_return) = if english {
        ("CREATE", "RETURN")
    } else {
        ("BINA", "PULANG")
    };
    match shape {
        Shape::Parens => format!(
            "{kw_let} x: I32 = {}1{};\n",
            "(".repeat(depth),
            ")".repeat(depth)
        ),
        Shape::Unary => format!("{kw_let} x: I32 = {}1;\n", "-".repeat(depth)),
        Shape::IfBlocks => format!(
            "{kw_fn} f() -> I32 {kw_start}\n{}{}{kw_return} 0;\n{kw_end}\n",
            format!("{kw_if} 1 > 0 {kw_start}\n").repeat(depth),
            format!("{kw_end}\n").repeat(depth)
        ),
    }
}

fn check(tag: &str, source: &str) -> Output {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("ldx_nesting_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("probe.ldx");
    std::fs::write(&file, source).expect("write");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .arg("check")
        .arg(&file)
        .current_dir(&dir)
        .output()
        .expect("run logicodex check");
    let _ = std::fs::remove_dir_all(&dir);
    output
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        ldx::categories(&String::from_utf8_lossy(&output.stderr))
    )
}

#[test]
fn depth_at_the_limit_is_accepted() {
    for (index, shape) in SHAPES.into_iter().enumerate() {
        for english in [false, true] {
            let out = check(
                &format!("ok{index}{english}"),
                &program(shape, ACCEPTED, english),
            );
            assert!(out.status.success(), "shape {index}: {}", text(&out));
        }
    }
}

#[test]
fn depth_over_the_limit_is_rejected_with_the_catalog_message() {
    for (index, shape) in SHAPES.into_iter().enumerate() {
        let out = check(&format!("over{index}"), &program(shape, REJECTED, false));
        let shown = text(&out);
        assert_eq!(out.status.code(), Some(1), "shape {index}: {shown}");
        assert!(shown.contains(EN_MESSAGE), "shape {index}: {shown}");
        assert!(shown.contains(MS_MESSAGE), "shape {index}: {shown}");
    }
}

#[test]
fn deep_probes_exit_with_a_diagnostic_and_do_not_crash() {
    for (index, shape) in SHAPES.into_iter().enumerate() {
        let out = check(&format!("probe{index}"), &program(shape, PROBE, false));
        // A stack overflow aborts by signal (no exit code); a diagnostic exits 1.
        assert_eq!(out.status.code(), Some(1), "shape {index}: {}", text(&out));
        assert!(text(&out).contains(EN_MESSAGE), "shape {index}");
    }
}

#[test]
fn english_and_malay_spellings_agree() {
    for (index, shape) in SHAPES.into_iter().enumerate() {
        for depth in [ACCEPTED, REJECTED, PROBE] {
            let ms = check(&format!("ms{index}{depth}"), &program(shape, depth, false));
            let en = check(&format!("en{index}{depth}"), &program(shape, depth, true));
            assert_eq!(
                ms.status.code(),
                en.status.code(),
                "shape {index} depth {depth}"
            );
            assert_eq!(
                text(&ms).contains(EN_MESSAGE),
                text(&en).contains(EN_MESSAGE),
                "shape {index} depth {depth}"
            );
        }
    }
}
