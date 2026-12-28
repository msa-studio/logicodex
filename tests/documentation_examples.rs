//! Documentation code-block gate.
//!
//! Every `ldx` block in the current front-door documents is checked with the
//! real compiler. Blocks marked `doc-test: error LDX-xxxx` are intentional
//! negative examples and must emit that diagnostic code.

use std::path::{Path, PathBuf};
use std::process::Command;

fn compiler() -> &'static str {
    env!("CARGO_BIN_EXE_logicodex")
}

fn blocks(text: &str) -> Vec<(String, Option<String>)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim() == "```ldx" {
            let marker = lines[..i]
                .iter()
                .rev()
                .take(2)
                .find_map(|line| line.strip_prefix("<!-- doc-test: error "))
                .and_then(|line| line.strip_suffix(" -->"))
                .map(str::to_owned);
            let start = i + 1;
            let mut end = start;
            while end < lines.len() && lines[end].trim() != "```" {
                end += 1;
            }
            assert!(
                end < lines.len(),
                "unterminated ldx block at line {}",
                start
            );
            out.push((lines[start..end].join("\n") + "\n", marker));
            i = end;
        }
        i += 1;
    }
    out
}

struct Project(PathBuf);

impl Project {
    fn new(name: &str, source: &str) -> Self {
        let mut dir = std::env::temp_dir();
        dir.push(format!("logicodex-doc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create documentation example directory");
        std::fs::write(dir.join("main.ldx"), source).expect("write documentation example");
        if source.contains("import math;") {
            std::fs::write(
                dir.join("math.ldx"),
                "public function add(a: I64, b: I64) -> I64 begin\n    return a + b;\nend\n",
            )
            .expect("write math module");
        }
        if source.contains("import matematik;") {
            std::fs::write(
                dir.join("matematik.ldx"),
                "public function tambah(a: I64, b: I64) -> I64 MULA\n    PULANG a + b;\nTAMAT\n",
            )
            .expect("write Malay math module");
        }
        Project(dir)
    }

    fn root(&self) -> PathBuf {
        self.0.join("main.ldx")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn check(root: &Path) -> (bool, String) {
    let output = Command::new(compiler())
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .arg("check")
        .arg(root)
        .output()
        .expect("spawn logicodex check for documentation example");
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    (output.status.success(), text)
}

#[test]
fn current_documentation_ldx_blocks_are_checked() {
    let documents = ["README.md", "docs/HANDBOOK.md", "examples/README.md"];
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut total = 0;

    for relative in documents {
        let text = std::fs::read_to_string(root.join(relative)).expect("read documentation");
        for (index, (source, expected_error)) in blocks(&text).into_iter().enumerate() {
            total += 1;
            let project = Project::new(&format!("{}-{index}", relative.replace('/', "-")), &source);
            let (success, diagnostics) = check(&project.root());
            match expected_error {
                Some(code) => {
                    assert!(!success, "{relative} block {index} unexpectedly passed");
                    assert!(
                        diagnostics.contains(&code),
                        "{relative} block {index} did not emit {code}:\n{diagnostics}"
                    );
                }
                None => assert!(
                    success,
                    "{relative} block {index} failed documentation check:\n{diagnostics}\nSOURCE:\n{source}"
                ),
            }
        }
    }

    assert!(total > 0, "documentation gate found no ldx blocks");
}
