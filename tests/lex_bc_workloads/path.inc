use super::*;

/// The small main also writes into a real `STR[8]`.
const SMALL: i64 = 8;

fn model(path: &str, cap: i64) -> String {
    let mut stack = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if stack.pop().is_none() {
                    return "escape []\n".to_string();
                }
            }
            name => stack.push(name),
        }
    }
    let joined = stack.join("/");
    let needed = joined.len() as i64;
    if needed > cap {
        format!("room {needed} []\n")
    } else {
        format!("ok {needed} [{joined}]\n")
    }
}

#[test]
fn path_normalizer_matches_model() {
    let edges = [
        "",
        "/",
        "////",
        ".",
        "./.",
        "..",
        "../a",
        "a/..",
        "a/../..",
        "a/../../b",
        "a/b/../c",
        "/a//b/./c/",
        "...",
        "a/.../..b/b..",
        ".hidden/..x",
        "std/./core/../io",
        "é/中/../🙂",
        "a\\..\\b",
        "abcdefgh",
        "abcdefghi",
        "abcd/efg",
        "abcd/efgh",
        "x/y/z/../../..",
    ];
    let long = "a/".repeat(2048);
    let deep = format!("{}{}", "a/".repeat(800), "../".repeat(800));
    let mut inputs: Vec<(i64, String)> = Vec::new();
    for path in edges.iter().map(|s| s.to_string()).chain([long, deep]) {
        for cap in [0, 3, 8, 4096] {
            inputs.push((cap, path.clone()));
        }
    }

    let pieces = [
        "/", "/", "/", ".", "..", "a", "b", "mod", "é", "中", " ", "\\",
    ];
    let mut rng = Rng(SEED);
    for _ in 0..GENERATED {
        let path = rng.text(&pieces, 20);
        inputs.push((rng.below(24) as i64, path));
    }

    let cases: Vec<Case> = inputs
        .iter()
        .map(|(cap, path)| Case {
            input: format!("{cap}\n{path}\n"),
            want: model(path, *cap) + &model(path, SMALL),
        })
        .collect();
    check("modpath", &cases);
}
