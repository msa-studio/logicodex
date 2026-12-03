//! NR-3 / A20-1 (PR-20, NR-2 M3): fail-closed enforcement.
//!
//! No Malay text appears in this file: Malay word lists live in fixtures.
//!
//! Covers A20-1.5: filesystem-derived M3 classification coverage, catalog key and
//! placeholder equality, `Diagnostic` / CLI output-site coverage, review state and
//! source-language enforcement. Every checker also has a synthetic negative test.

use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------------------
// Source scanning helpers
// ---------------------------------------------------------------------------

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

/// Non-test code of `rel` (everything before the first `#[cfg(test)]`).
fn production_code(rel: &str) -> String {
    let source = read(rel);
    match source.find("\n#[cfg(test)]") {
        Some(end) => source[..end].to_string(),
        None => source,
    }
}

/// `code` with `//` comments and block comments blanked, line structure kept.
fn strip_comments(code: &str) -> String {
    let bytes: Vec<char> = code.chars().collect();
    let mut out = String::with_capacity(code.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == '"' {
            out.push(c);
            i += 1;
            while i < bytes.len() && bytes[i] != '"' {
                if bytes[i] == '\\' && i + 1 < bytes.len() {
                    out.push(bytes[i]);
                    i += 1;
                }
                out.push(bytes[i]);
                i += 1;
            }
            if i < bytes.len() {
                out.push('"');
                i += 1;
            }
        } else if c == '/' && bytes.get(i + 1) == Some(&'/') {
            while i < bytes.len() && bytes[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && bytes.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == '*' && bytes[i + 1] == '/') {
                if bytes[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i += 2;
        } else if c == '\'' {
            // char literal such as '"' or '\n'; a lifetime has no closing quote.
            let plain = bytes.get(i + 2) == Some(&'\'');
            let escaped = bytes.get(i + 1) == Some(&'\\') && bytes.get(i + 3) == Some(&'\'');
            if plain {
                i += 3;
            } else if escaped {
                i += 4;
            } else {
                out.push(c);
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// `(line, content)` of every string literal in comment-stripped `code`.
fn string_literals(code: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = code.chars().collect();
    let mut found = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\n' => {
                line += 1;
                i += 1;
            }
            '"' => {
                let start_line = line;
                let mut text = String::new();
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                    }
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    text.push(chars[i]);
                    i += 1;
                }
                i += 1;
                found.push((start_line, text));
            }
            _ => i += 1,
        }
    }
    found
}

const M3_FIXED: &[&str] = &["src/semantic.rs", "src/semantic/type_checker.rs"];
const M3_DIRS: &[&str] = &["src/net", "src/tier2"];

/// Constructs that emit text to a user, a log, an error value or a generated file.
const OUTPUT_MARKERS: &[&str] = &[
    "#[error(",
    "panic!(",
    ".expect(",
    "unreachable!(",
    "anyhow!(",
    "bail!(",
    "eprintln!(",
    "println!(",
    "eprint!(",
    "print!(",
    "write!(",
    "writeln!(",
];

/// Symbols through which a diagnostic or catalog message would be built.
const DIAGNOSTIC_SYMBOLS: &[&str] = &[
    "Diagnostic",
    "message_ms",
    "message_en",
    "CatalogError",
    "render_pair",
    "messages::",
];

fn json(rel: &str) -> serde_json::Value {
    serde_json::from_str(&read(rel)).unwrap_or_else(|e| panic!("parse {rel}: {e}"))
}

fn rust_files_in(dir: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![root().join(dir)];
    while let Some(path) = stack.pop() {
        for entry in std::fs::read_dir(&path).unwrap_or_else(|e| panic!("{path:?}: {e}")) {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(
                    path.strip_prefix(root())
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    found.sort();
    found
}

/// Every M3 file, derived from the filesystem.
fn m3_files() -> Vec<String> {
    let mut files: Vec<String> = M3_FIXED.iter().map(|f| f.to_string()).collect();
    for dir in M3_DIRS {
        files.extend(rust_files_in(dir));
    }
    files.sort();
    files
}

fn is_prose(text: &str) -> bool {
    let words = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.chars().count() >= 2)
        .count();
    words >= 2 && text.contains(char::is_whitespace)
}

/// Lines of `code` (comments already stripped) that are message sites.
fn site_lines(code: &str) -> BTreeSet<usize> {
    let mut lines: BTreeSet<usize> = string_literals(code)
        .into_iter()
        .filter(|(_, text)| is_prose(text))
        .map(|(line, _)| line)
        .collect();
    for (index, line) in code.lines().enumerate() {
        if OUTPUT_MARKERS.iter().any(|marker| line.contains(marker)) {
            lines.insert(index + 1);
        }
    }
    lines
}

fn m3_site_lines(rel: &str) -> BTreeSet<usize> {
    site_lines(&strip_comments(&production_code(rel)))
}

fn m3_record() -> serde_json::Value {
    json("docs/governance/nr2-message-classification.json")["m3"].clone()
}

fn words(rel: &str) -> BTreeSet<String> {
    read(rel)
        .lines()
        .map(str::trim)
        .filter(|w| !w.is_empty() && !w.starts_with('#'))
        .map(str::to_lowercase)
        .collect()
}

fn malay_words() -> BTreeSet<String> {
    let mut all = words("tests/fixtures/nr3_m2/malay_words.txt");
    all.extend(words("tests/fixtures/nr3_m3/malay_words_extra.txt"));
    all
}

fn malay_hits(text: &str, list: &BTreeSet<String>) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| list.contains(*token))
        .map(str::to_string)
        .collect()
}

fn is_alias_table_row(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("(\"") && line.contains("\", TokenKind::")
}

// ---------------------------------------------------------------------------
// 1. Classification coverage derived from the filesystem
// ---------------------------------------------------------------------------

/// Problems between `listed` (file -> classified lines) and the computed sites.
fn coverage_problems(
    computed: &BTreeMap<String, BTreeSet<usize>>,
    listed: &BTreeMap<String, BTreeSet<usize>>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for (file, lines) in computed {
        let have = listed.get(file).cloned().unwrap_or_default();
        for line in lines.difference(&have) {
            problems.push(format!("{file}:{line}: message site not classified"));
        }
        for line in have.difference(lines) {
            problems.push(format!("{file}:{line}: stale classification entry"));
        }
    }
    for file in listed.keys() {
        if !computed.contains_key(file) {
            problems.push(format!("{file}: classified but not an M3 file"));
        }
    }
    problems
}

fn listed_sites(record: &serde_json::Value) -> BTreeMap<String, BTreeSet<usize>> {
    let mut listed: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for site in record["sites"].as_array().expect("m3.sites") {
        listed
            .entry(site["file"].as_str().unwrap().to_string())
            .or_default()
            .insert(site["line"].as_u64().unwrap() as usize);
    }
    listed
}

#[test]
fn m3_scope_files_equal_the_filesystem() {
    let record = m3_record();
    let scope: Vec<String> = record["scope_files"]
        .as_array()
        .expect("m3.scope_files")
        .iter()
        .map(|f| f.as_str().unwrap().to_string())
        .collect();
    assert_eq!(scope, m3_files(), "m3.scope_files vs src/ on disk");
    let described: BTreeSet<String> = record["files"]
        .as_array()
        .expect("m3.files")
        .iter()
        .map(|f| f["file"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        described,
        scope.iter().cloned().collect::<BTreeSet<_>>(),
        "every M3 file needs a reachability entry"
    );
}

#[test]
fn m3_every_message_site_is_classified_and_no_entry_is_stale() {
    let record = m3_record();
    let computed: BTreeMap<String, BTreeSet<usize>> = m3_files()
        .into_iter()
        .map(|file| {
            let lines = m3_site_lines(&file);
            (file, lines)
        })
        .filter(|(_, lines)| !lines.is_empty())
        .collect();
    let problems = coverage_problems(&computed, &listed_sites(&record));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn m3_site_entries_are_well_formed_and_class_i_has_unreachability_evidence() {
    let record = m3_record();
    let canonical = json("dict/messages.json");
    let gaps = json("docs/governance/stage-b-known-lowering-gaps.json");
    let gap_ids: BTreeSet<&str> = gaps["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["id"].as_str().unwrap())
        .collect();
    let visible: BTreeMap<&str, bool> = record["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["file"].as_str().unwrap(),
                f["user_visible"].as_bool().expect("user_visible"),
            )
        })
        .collect();
    let mut cache: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for site in record["sites"].as_array().unwrap() {
        let file = site["file"].as_str().unwrap();
        let line = site["line"].as_u64().unwrap() as usize;
        let class = site["class"].as_str().unwrap();
        let key = site["key"].as_str().unwrap_or("");
        assert!(!site["text"].as_str().unwrap().is_empty(), "{file}:{line}");
        let lines = cache
            .entry(file.to_string())
            .or_insert_with(|| read(file).lines().map(str::to_string).collect());
        let source = lines
            .get(line - 1)
            .unwrap_or_else(|| panic!("{file}:{line}"));
        match class {
            "I" => {
                assert_eq!(key, "ice", "{file}:{line}");
                assert_eq!(
                    visible.get(file),
                    Some(&false),
                    "{file}:{line}: class I requires a file proven not user-visible"
                );
            }
            "U" | "R" => {
                assert_eq!(
                    visible.get(file),
                    Some(&true),
                    "{file}:{line}: class {class} requires a user-visible file"
                );
                let entry = &canonical["messages"][key];
                assert_eq!(entry["class"], class, "{file}:{line}: `{key}` class");
                assert!(source.contains(&format!("\"{key}\"")), "{file}:{line}");
                if class == "R" {
                    let gap = site["gap_id"].as_str().expect("R site needs gap_id");
                    assert!(gap_ids.contains(gap), "{file}:{line}: unknown gap {gap}");
                }
            }
            other => panic!("{file}:{line}: class {other}"),
        }
    }
}

#[test]
fn m3_coverage_checker_rejects_unclassified_and_stale_sites() {
    let computed = BTreeMap::from([("src/x.rs".to_string(), BTreeSet::from([3usize, 9]))]);
    let listed = BTreeMap::from([("src/x.rs".to_string(), BTreeSet::from([3usize, 12]))]);
    let problems = coverage_problems(&computed, &listed).join("\n");
    assert!(problems.contains("src/x.rs:9: message site not classified"));
    assert!(problems.contains("src/x.rs:12: stale classification entry"));
    let extra = BTreeMap::from([("src/y.rs".to_string(), BTreeSet::from([1usize]))]);
    assert!(coverage_problems(&computed, &extra)
        .join("\n")
        .contains("src/y.rs: classified but not an M3 file"));
}

#[test]
fn site_detector_finds_prose_literals_and_output_macros() {
    let code = "let a = \"two words\";\nlet b = \"single\";\nwrite!(f, \"x\")?;\n";
    assert_eq!(site_lines(code), BTreeSet::from([1usize, 3]));
}

// ---------------------------------------------------------------------------
// 2. Unreachability evidence (mechanical, per file)
// ---------------------------------------------------------------------------

/// Code of every `src/` file outside `exclude`, comments stripped, non-test only.
fn outside_code(exclude: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
    rust_files_in("src")
        .into_iter()
        .filter(|f| !exclude(f))
        .map(|f| {
            let code = strip_comments(&production_code(&f));
            (f, code)
        })
        .collect()
}

fn is_m3(file: &str) -> bool {
    m3_files().iter().any(|m| m == file)
}

/// Identifier-ish tokens `prefix...` found in `code` (path characters included).
fn path_refs(code: &str, prefix: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = code;
    while let Some(at) = rest.find(prefix) {
        let tail = &rest[at..];
        let end = tail
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
            .unwrap_or(tail.len());
        found.insert(tail[..end].to_string());
        rest = &tail[end.max(1)..];
    }
    found
}

fn check_not_compiled(file: &str) -> Result<(), String> {
    let module = file.split('/').nth(1).unwrap();
    for entry in ["src/lib.rs", "src/main.rs"] {
        let code = strip_comments(&production_code(entry));
        for line in code.lines() {
            let line = line.trim();
            if line.starts_with(&format!("mod {module}"))
                || line.starts_with(&format!("pub mod {module}"))
            {
                return Err(format!("{entry} declares module `{module}`"));
            }
        }
    }
    for (other, code) in outside_code(&|f| f.starts_with(&format!("src/{module}/"))) {
        if !path_refs(&code, &format!("{module}::")).is_empty()
            && code.contains(&format!("crate::{module}::"))
        {
            return Err(format!("{other} references crate::{module}::"));
        }
        if code.contains(&format!("#[path = \"{module}/")) {
            return Err(format!("{other} includes {module} through #[path]"));
        }
    }
    Ok(())
}

/// `tier2` is reachable from the CLI only through `validate_capabilities` in
/// `src/main.rs`, which calls these two functions and discards parse errors.
const TIER2_ALLOWED_ENTRIES: &[&str] = &[
    "logicodex::tier2::gate::GateRef::parse",
    "logicodex::tier2::gate::all_standard_domains",
];

/// Files that define a `TIER2_ALLOWED_ENTRIES` function: the only tier2 files with
/// code on a CLI command path.
fn tier2_entry_files() -> BTreeSet<String> {
    TIER2_ALLOWED_ENTRIES
        .iter()
        .map(|p| {
            let module: Vec<&str> = p["logicodex::tier2::".len()..].split("::").collect();
            format!("src/tier2/{}.rs", module[0])
        })
        .collect()
}

/// File reachability: `src/main.rs` is the only code outside tier2 that names it,
/// and only through the allowed entry points.
fn check_tier2_entry_points(_file: &str) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    // `src/net` is excluded: it is never compiled (see `not_compiled`).
    for (other, code) in outside_code(&|f| f.starts_with("src/tier2/") || f.starts_with("src/net/"))
    {
        for found in path_refs(&code, "tier2::") {
            // `logicodex::tier2::...` prefix is part of the matched token above only
            // when it starts there; normalise on the `tier2::` suffix.
            seen.insert(format!("{other}|{found}"));
        }
    }
    let allowed: BTreeSet<String> = TIER2_ALLOWED_ENTRIES
        .iter()
        .map(|p| format!("src/main.rs|{}", &p["logicodex::".len()..]))
        .collect();
    if seen != allowed {
        return Err(format!("tier2 references outside tier2: {seen:?}"));
    }
    Ok(())
}

/// Every repository `.rs` file (outside `target/` and this file, whose literals
/// name the patterns), comments stripped, test modules included.
fn repo_rust_code() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut stack = vec![root()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if name != "target" && !name.starts_with('.') {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                let rel = path
                    .strip_prefix(root())
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if rel != "tests/nr3_enforcement.rs" {
                    let code = strip_comments(&read(&rel));
                    found.push((rel, code));
                }
            }
        }
    }
    found.sort();
    found
}

/// Whitespace removed, so `GateRef :: parse` and `GateRef::parse` look alike.
fn squash(code: &str) -> String {
    code.split_whitespace().collect()
}

/// `code` with string-literal contents replaced by `x` (same byte length), so
/// braces and commas inside literals never affect structure scanning.
fn mask_literals(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut in_str = false;
    let mut escaped = false;
    for c in code.chars() {
        if in_str {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
                out.push(c);
                continue;
            }
            out.extend(std::iter::repeat('x').take(c.len_utf8()));
        } else {
            in_str = c == '"';
            out.push(c);
        }
    }
    out
}

/// Index of the delimiter closing the one at `open` in masked code.
fn matching_close(masked: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in masked.char_indices().skip_while(|(i, _)| *i < open) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Top-level match arms of the block opening at `open`: (pattern, body) pairs.
fn match_arms(code: &str, masked: &str, open: usize) -> Option<Vec<(String, String)>> {
    let close = matching_close(masked, open)?;
    let mut arms = Vec::new();
    let mut pos = open + 1;
    while masked[pos..close].trim().len() > 0 {
        let rest = &masked[pos..close];
        let mut depth = 0usize;
        let mut arrow = None;
        for (i, c) in rest.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.checked_sub(1)?,
                '=' if depth == 0 && rest[i..].starts_with("=>") => {
                    arrow = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let arrow = arrow?;
        let pattern = code[pos..pos + arrow].trim().to_string();
        let mut body_start = pos + arrow + 2;
        while masked[body_start..].starts_with(char::is_whitespace) {
            body_start += 1;
        }
        let body_end = if masked[body_start..].starts_with('{') {
            matching_close(masked, body_start)? + 1
        } else {
            let mut depth = 0usize;
            let mut end = close;
            for (i, c) in masked[body_start..close].char_indices() {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth = depth.checked_sub(1)?,
                    ',' if depth == 0 => {
                        end = body_start + i;
                        break;
                    }
                    _ => {}
                }
            }
            end
        };
        arms.push((pattern, code[body_start..body_end].trim().to_string()));
        pos = body_end;
        if masked[pos..close].starts_with(',') {
            pos += 1;
        }
    }
    Some(arms)
}

/// Every way a file can call `GateRef::parse`, found in comment-stripped code.
/// Returns (direct call count, alias or indirect-use findings).
fn gate_parse_uses(code: &str) -> (usize, Vec<String>) {
    let squashed = squash(code);
    let spaced = code.split_whitespace().collect::<Vec<_>>().join(" ");
    let calls = squashed.matches("GateRef::parse").count();
    let mut findings = Vec::new();
    let indirect: &[(&str, &str)] = &[
        ("<GateRef>::parse", "qualified call"),
        ("GateRef>::parse", "qualified call"),
        ("parse::<GateRef>", "turbofish parse"),
        ("GateRef::{", "braced import of GateRef items"),
        ("gate::*", "glob import of gate"),
        ("tier2::*", "glob import of tier2"),
        ("Self::parse(", "Self::parse call"),
    ];
    for (needle, what) in indirect {
        if squashed.contains(needle) {
            findings.push(format!("{what}: `{needle}`"));
        }
    }
    for alias in ["GateRef as ", "GateParseError as ", "gate as ", "tier2 as "] {
        if spaced.contains(alias) {
            findings.push(format!("alias: `{alias}`"));
        }
    }
    if squashed.contains("=GateRef;") || squashed.contains("=gate::GateRef;") {
        findings.push("type alias of GateRef".to_string());
    }
    (calls, findings)
}

/// Expected `GateRef::parse` call sites in the repository, by file, with how each
/// is kept away from users. `main.rs` is proven structurally (see
/// `check_validate_capabilities`); `test_target` files are integration-test
/// targets, never compiled into the `logicodex` binary.
const GATE_PARSE_SITES: &[(&str, usize, &str)] = &[
    ("src/main.rs", 1, "catalog_rendered_error_discarded"),
    ("tests/capability_fabric.rs", 4, "test_target"),
];

/// Inventory problems for `files` (path, comment-stripped code): any call site,
/// alias, or `GateParseError` mention beyond `GATE_PARSE_SITES`.
fn gate_parse_inventory_problems(files: &[(String, String)]) -> Vec<String> {
    let mut problems = Vec::new();
    for (file, code) in files {
        let (calls, findings) = gate_parse_uses(code);
        let expected = GATE_PARSE_SITES
            .iter()
            .find(|(f, _, _)| f == file)
            .map_or(0, |(_, n, _)| *n);
        if calls != expected {
            problems.push(format!(
                "{file}: {calls} GateRef::parse call(s), expected {expected}"
            ));
        }
        for finding in findings {
            problems.push(format!("{file}: {finding}"));
        }
        let names_error = squash(code).contains("GateParseError");
        if names_error && file != "src/tier2/gate.rs" && file != "src/tier2/mod.rs" {
            problems.push(format!("{file}: names GateParseError"));
        }
    }
    for (file, _, _) in GATE_PARSE_SITES {
        if !files.iter().any(|(f, _)| f == file) {
            problems.push(format!("{file}: expected call-site file is missing"));
        }
    }
    problems
}

/// A `test_target` call site must sit directly in a `#[test]` function of a file
/// under `tests/` that no other source file includes.
fn test_target_problems(file: &str, code: &str, others: &[(String, String)]) -> Vec<String> {
    let mut problems = Vec::new();
    if !file.starts_with("tests/") || file[6..].contains('/') {
        problems.push(format!("{file}: not a top-level integration test target"));
    }
    let stem = file.trim_start_matches("tests/").trim_end_matches(".rs");
    for (other, other_code) in others {
        if other != file && other_code.contains(stem) {
            problems.push(format!("{other}: names test target `{stem}`"));
        }
    }
    let mut rest = 0;
    while let Some(at) = code[rest..].find("GateRef::parse") {
        let at = rest + at;
        rest = at + 1;
        let head = &code[..at];
        let Some(fn_at) = head.rfind("fn ") else {
            problems.push(format!("{file}: call outside a function"));
            continue;
        };
        let item_start = head[..fn_at].rfind('}').map_or(0, |i| i + 1);
        if !head[item_start..fn_at].contains("#[test]") {
            problems.push(format!("{file}: call outside a #[test] function"));
        }
    }
    problems
}

/// Structural proof for the one production call site: the call is the sole
/// scrutinee of a two-arm `match` inside `validate_capabilities`; the `Err` arm
/// is exactly `Err(_)` (the error is discarded, never bound) and its body is the
/// catalog render `cli.capability_malformed`.
fn check_validate_capabilities(
    main_code: &str,
    catalog_has: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let masked = mask_literals(main_code);
    let fn_at = masked
        .find("fn validate_capabilities")
        .ok_or("fn validate_capabilities not found")?;
    let body_open = fn_at + masked[fn_at..].find('{').ok_or("no function body")?;
    let body_close = matching_close(&masked, body_open).ok_or("unbalanced function body")?;
    let call = "logicodex::tier2::gate::GateRef::parse(req)";
    if squash(&masked).matches("GateRef").count() != 1 {
        return Err("main.rs mentions GateRef other than the single parse call".into());
    }
    let call_at = masked
        .find(call)
        .ok_or("GateRef::parse(req) call not found")?;
    if !(body_open..body_close).contains(&call_at) {
        return Err("GateRef::parse call is outside validate_capabilities".into());
    }
    let before = masked[..call_at].trim_end();
    if !before.ends_with("match") || !before[..before.len() - 5].ends_with(char::is_whitespace) {
        return Err("GateRef::parse call is not a match scrutinee".into());
    }
    let after = masked[call_at + call.len()..].trim_start();
    if !after.starts_with('{') {
        return Err("GateRef::parse scrutinee is followed by more than the match block".into());
    }
    let block_open = masked.len() - after.len();
    let arms = match_arms(main_code, &masked, block_open).ok_or("cannot parse match arms")?;
    if arms.len() != 2 {
        return Err(format!("parse match has {} arms, expected 2", arms.len()));
    }
    let ok_pattern = arms[0]
        .0
        .strip_prefix("Ok(")
        .and_then(|p| p.strip_suffix(')'));
    if !ok_pattern.is_some_and(|b| {
        !b.is_empty() && b.chars().all(|c| c.is_alphanumeric() || c == '_') && b != "_"
    }) {
        return Err(format!(
            "first arm is `{}`, expected `Ok(<binding>)`",
            arms[0].0
        ));
    }
    if arms[1].0 != "Err(_)" {
        return Err(format!("error arm is `{}`, expected `Err(_)`", arms[1].0));
    }
    let err_body = squash(&arms[1].1);
    let render = "errors.push(messages::render_pair(\"cli.capability_malformed\",";
    if !err_body.starts_with(render) || !err_body.ends_with("))") {
        return Err("Err(_) arm is not a catalog render of cli.capability_malformed".into());
    }
    if !catalog_has("cli.capability_malformed") {
        return Err("catalog key cli.capability_malformed is missing".into());
    }
    Ok(())
}

/// Message-site visibility: the `GateRef::parse` error never reaches the user.
/// Enumerates every call site in the repository, requires it to match
/// `GATE_PARSE_SITES`, and structurally proves each class.
fn check_tier2_parse_error_discarded(_file: &str) -> Result<(), String> {
    let files = repo_rust_code();
    let problems = gate_parse_inventory_problems(&files);
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    for (file, _, kind) in GATE_PARSE_SITES {
        let code = &files.iter().find(|(f, _)| f == file).unwrap().1;
        match *kind {
            "catalog_rendered_error_discarded" => {
                let catalog = read("dict/messages.json");
                check_validate_capabilities(code, &|key| catalog.contains(&format!("\"{key}\"")))?;
            }
            "test_target" => {
                let problems = test_target_problems(file, code, &files);
                if !problems.is_empty() {
                    return Err(problems.join("; "));
                }
            }
            other => return Err(format!("{file}: unknown call-site kind `{other}`")),
        }
    }
    Ok(())
}

fn check_no_external_references(file: &str) -> Result<(), String> {
    const SYMBOLS: &[&str] = &[
        "SemanticError",
        "Analyzer",
        "TypeChecker",
        "TypeCheckResult",
        "SeverityPolicy",
        "type_checker",
        "crate::semantic::",
        "semantic::SemanticError",
    ];
    let own = |f: &str| f == file;
    for (other, code) in outside_code(&|f| own(f)) {
        // The sibling M3 files and `tier2/pass.rs` (unreachable, see tier2) are the
        // only code allowed to name these symbols; `semantic_gate` is a different module.
        if is_m3(&other) {
            continue;
        }
        for symbol in SYMBOLS {
            let hit = code
                .lines()
                .any(|l| l.contains(symbol) && !l.contains("semantic_gate"));
            if hit {
                return Err(format!("{other} references `{symbol}`"));
            }
        }
    }
    Ok(())
}

fn run_check(name: &str, file: &str) -> Result<(), String> {
    match name {
        "not_compiled" => check_not_compiled(file),
        "tier2_entry_points" => check_tier2_entry_points(file),
        "tier2_parse_error_discarded" => check_tier2_parse_error_discarded(file),
        "no_external_references" => check_no_external_references(file),
        other => Err(format!("unknown evidence check `{other}`")),
    }
}

/// What an evidence check establishes about a file.
fn check_proves(check: &str) -> &'static [&'static str] {
    match check {
        "not_compiled" | "no_external_references" => &["file_unreachable"],
        "tier2_entry_points" => &["entry_set"],
        "tier2_parse_error_discarded" => &["not_user_visible"],
        _ => &[],
    }
}

/// Consistency of a file record's `file_reachable` / `user_visible` pair with its
/// evidence. Reachability of the file and visibility of its message text are
/// separate claims and each needs its own proof.
fn reachability_problems(entry: &serde_json::Value, entry_files: &BTreeSet<String>) -> Vec<String> {
    let file = entry["file"].as_str().unwrap_or("?");
    let mut problems = Vec::new();
    let (Some(reachable), Some(visible)) = (
        entry["file_reachable"].as_bool(),
        entry["user_visible"].as_bool(),
    ) else {
        return vec![format!(
            "{file}: file_reachable and user_visible must both be booleans"
        )];
    };
    if entry.get("cli_reachable").is_some() {
        problems.push(format!("{file}: obsolete `cli_reachable` field"));
    }
    if visible && !reachable {
        problems.push(format!("{file}: user_visible requires file_reachable"));
    }
    let checks: Vec<&str> = entry["evidence"]
        .as_array()
        .map(|a| a.iter().filter_map(|n| n["check"].as_str()).collect())
        .unwrap_or_default();
    let proven = |what: &str| checks.iter().any(|c| check_proves(c).contains(&what));
    let in_entry_set = entry_files.contains(file);
    if reachable != in_entry_set && proven("entry_set") {
        problems.push(format!(
            "{file}: file_reachable={reachable} contradicts the tier2 entry set"
        ));
    }
    if reachable {
        if !(proven("entry_set") && in_entry_set) {
            problems.push(format!("{file}: file_reachable needs entry-point evidence"));
        }
    } else if !(proven("file_unreachable") || (proven("entry_set") && !in_entry_set)) {
        problems.push(format!(
            "{file}: not file_reachable needs unreachability evidence"
        ));
    }
    if !visible && reachable && !proven("not_user_visible") {
        problems.push(format!(
            "{file}: reachable but not user_visible needs message-visibility evidence"
        ));
    }
    problems
}

#[test]
fn m3_class_i_files_are_proven_not_user_visible() {
    let entry_files = tier2_entry_files();
    for entry in m3_record()["files"].as_array().unwrap() {
        let file = entry["file"].as_str().unwrap();
        assert_eq!(
            entry["user_visible"], false,
            "{file}: needs a catalog migration"
        );
        let problems = reachability_problems(entry, &entry_files);
        assert!(problems.is_empty(), "{problems:?}");
        let notes = entry["evidence"].as_array().expect("evidence");
        assert!(!notes.is_empty(), "{file}: no call-graph evidence");
        for note in notes {
            assert!(
                note["note"].as_str().is_some_and(|n| !n.is_empty()),
                "{file}"
            );
            let check = note["check"].as_str().expect("check name");
            if let Err(problem) = run_check(check, file) {
                panic!("{file}: evidence `{check}` no longer holds: {problem}");
            }
        }
    }
}

#[test]
fn tier2_gate_is_file_reachable_but_not_user_visible() {
    let record = m3_record();
    let files = record["files"].as_array().unwrap();
    let flags = |name: &str| {
        let e = files.iter().find(|f| f["file"] == name).expect(name);
        (e["file_reachable"].clone(), e["user_visible"].clone())
    };
    assert_eq!(flags("src/tier2/gate.rs"), (true.into(), false.into()));
    assert_eq!(
        tier2_entry_files(),
        BTreeSet::from(["src/tier2/gate.rs".to_string()])
    );
    for other in ["src/tier2/pass.rs", "src/tier2/mod.rs", "src/net/mod.rs"] {
        assert_eq!(flags(other), (false.into(), false.into()), "{other}");
    }
}

#[test]
fn reachability_checker_rejects_inconsistent_records() {
    let entry_files = tier2_entry_files();
    let rec = |reachable: serde_json::Value, visible: serde_json::Value, checks: &[&str]| {
        serde_json::json!({
            "file": "src/tier2/gate.rs",
            "file_reachable": reachable,
            "user_visible": visible,
            "evidence": checks.iter().map(|c| serde_json::json!({"check": c, "note": "n"})).collect::<Vec<_>>(),
        })
    };
    let gate = ["tier2_entry_points", "tier2_parse_error_discarded"];
    assert!(reachability_problems(&rec(true.into(), false.into(), &gate), &entry_files).is_empty());
    // The reported defect: gate.rs claimed unreachable although it is compiled and called.
    assert!(
        !reachability_problems(&rec(false.into(), false.into(), &gate), &entry_files).is_empty()
    );
    // Reachable but visibility unproven.
    assert!(!reachability_problems(
        &rec(true.into(), false.into(), &["tier2_entry_points"]),
        &entry_files
    )
    .is_empty());
    // Visible without reachable, missing and non-boolean fields, obsolete field.
    assert!(
        !reachability_problems(&rec(false.into(), true.into(), &gate), &entry_files).is_empty()
    );
    assert!(!reachability_problems(
        &rec(true.into(), serde_json::Value::Null, &gate),
        &entry_files
    )
    .is_empty());
    let mut old = rec(true.into(), false.into(), &gate);
    old["cli_reachable"] = false.into();
    assert!(!reachability_problems(&old, &entry_files).is_empty());
    // No evidence at all.
    assert!(!reachability_problems(&rec(false.into(), false.into(), &[]), &entry_files).is_empty());
}

const GOOD_MAIN: &str = r#"
fn validate_capabilities(program: &Program) -> Result<()> {
    let mut errors: Vec<String> = Vec::new();
    for stmt in &program.statements {
        match logicodex::tier2::gate::GateRef::parse(req) {
            Ok(g) => {
                eprintln!("{}", messages::render_pair("cli.capability_not_standard", &[]));
            }
            Err(_) => errors.push(messages::render_pair(
                "cli.capability_malformed",
                &[("service", name.to_string())],
            )),
        }
    }
    Ok(())
}
"#;

fn main_problem(src: &str) -> Result<(), String> {
    check_validate_capabilities(&strip_comments(src), &|k| k == "cli.capability_malformed")
}

#[test]
fn gate_parse_call_sites_are_enumerated_and_structurally_proven() {
    let files = repo_rust_code();
    let problems = gate_parse_inventory_problems(&files);
    assert!(problems.is_empty(), "{problems:?}");
    for (file, count, kind) in GATE_PARSE_SITES {
        let code = &files.iter().find(|(f, _)| f == file).unwrap().1;
        assert_eq!(gate_parse_uses(code).0, *count, "{file} ({kind})");
    }
    assert_eq!(GATE_PARSE_SITES.iter().map(|(_, n, _)| n).sum::<usize>(), 5);
    assert_eq!(
        check_tier2_parse_error_discarded("src/tier2/gate.rs"),
        Ok(())
    );
}

#[test]
fn gate_parse_checkers_reject_aliases_extra_sites_and_unrelated_err_windows() {
    assert_eq!(main_problem(GOOD_MAIN), Ok(()));
    let bad = |from: &str, to: &str| main_problem(&GOOD_MAIN.replace(from, to));
    // Error bound and rendered: the library error text would reach the user.
    assert!(bad(
        "Err(_) => errors.push(",
        "Err(e) => errors.push(format!(\"{e}\"), //"
    )
    .is_err());
    assert!(bad("Err(_) =>", "Err(e) =>").is_err());
    // Error arm not the catalog render.
    assert!(bad("\"cli.capability_malformed\"", "\"cli.other\"").is_err());
    assert!(bad("Err(_) => errors.push(", "Err(_) => eprintln!(").is_err());
    // Extra or wildcard arm.
    assert!(bad("Err(_) =>", "_ => ()\n            , Err(_) =>").is_err());
    // Propagated with `?` instead of matched.
    assert!(bad(
        "match logicodex::tier2::gate::GateRef::parse(req) {",
        "let _ = logicodex::tier2::gate::GateRef::parse(req)?; match x {"
    )
    .is_err());
    // Aliased call: no longer the exact scrutinee.
    assert!(bad(
        "logicodex::tier2::gate::GateRef::parse(req)",
        "G::parse(req)"
    )
    .is_err());
    // A nearby, unrelated `Err(_)` must not satisfy the check (the old window test did).
    let window = GOOD_MAIN.replace(
        "Err(_) => errors.push(",
        "Err(e) => errors.push(format!(\"{e}\")),\n            _ => (),\n        }\n        match other() {\n            Err(_) => errors.push(",
    );
    assert!(main_problem(&window).is_err());
    // A second mention of GateRef.
    assert!(bad("let mut errors", "let _t: GateRef; let mut errors").is_err());
    // Missing catalog key.
    assert!(check_validate_capabilities(&strip_comments(GOOD_MAIN), &|_| false).is_err());
    // Call outside validate_capabilities.
    assert!(main_problem(&GOOD_MAIN.replace("fn validate_capabilities", "fn other")).is_err());

    // Inventory: aliases, additional call sites and error mentions.
    let file = |name: &str, code: &str| (name.to_string(), strip_comments(code));
    let base = || {
        vec![
            file("src/main.rs", "GateRef::parse(req)"),
            file(
                "tests/capability_fabric.rs",
                "GateRef::parse(a);GateRef::parse(b);GateRef::parse(c);GateRef::parse(d);",
            ),
        ]
    };
    assert!(gate_parse_inventory_problems(&base()).is_empty());
    for (name, code) in [
        (
            "src/other.rs",
            "use logicodex::tier2::gate::GateRef as G; G::parse(x);",
        ),
        ("src/other.rs", "GateRef::parse(x)"),
        ("src/other.rs", "GateRef :: parse(x)"),
        ("src/other.rs", "<GateRef>::parse(x)"),
        ("src/other.rs", "let g = x.parse::<GateRef>();"),
        (
            "src/other.rs",
            "use logicodex::tier2::gate::GateRef::{parse};",
        ),
        ("src/other.rs", "use logicodex::tier2 as t;"),
        ("src/other.rs", "use logicodex::tier2::gate::*;"),
        ("src/other.rs", "type G = GateRef;"),
        ("src/other.rs", "fn f(e: GateParseError) {}"),
        ("src/tier2/pass.rs", "Self::parse(x)"),
    ] {
        let mut files = base();
        files.push(file(name, code));
        assert!(!gate_parse_inventory_problems(&files).is_empty(), "{code}");
    }
    let mut more = base();
    more[0] = file("src/main.rs", "GateRef::parse(a); GateRef::parse(b);");
    assert!(!gate_parse_inventory_problems(&more).is_empty());
    let mut fewer = base();
    fewer.pop();
    assert!(!gate_parse_inventory_problems(&fewer).is_empty());

    // Test-target proof: call outside `#[test]`, nested path, or included elsewhere.
    let t = |f: &str, code: &str| test_target_problems(f, code, &[]);
    assert!(t("tests/x.rs", "#[test]\nfn a() { GateRef::parse(s); }").is_empty());
    assert!(!t("tests/x.rs", "fn helper() { GateRef::parse(s); }").is_empty());
    assert!(!t("tests/sub/x.rs", "#[test]\nfn a() { GateRef::parse(s); }").is_empty());
    assert!(!t("src/x.rs", "#[test]\nfn a() { GateRef::parse(s); }").is_empty());
    let others = [file("src/main.rs", "mod x;")];
    assert!(!test_target_problems("tests/x.rs", "#[test]\nfn a() {}", &others).is_empty());
}

#[test]
fn evidence_checks_fail_closed() {
    assert!(run_check("no_such_check", "src/net/mod.rs").is_err());
    let refs = path_refs("a tier2::gate::x(); b tier2::pass::y", "tier2::");
    assert_eq!(
        refs,
        BTreeSet::from(["tier2::gate::x".to_string(), "tier2::pass::y".to_string()])
    );
}

// ---------------------------------------------------------------------------
// 3. Catalog key and placeholder equality
// ---------------------------------------------------------------------------

fn placeholder_set(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after.find('}').expect("unterminated placeholder");
        found.insert(after[..close].to_string());
        rest = &after[close + 1..];
    }
    found
}

/// Problems between canonical entries (`en`, `params`) and the Malay templates.
fn catalog_problems(
    canonical: &serde_json::Map<String, serde_json::Value>,
    ms: &serde_json::Map<String, serde_json::Value>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let en_keys: BTreeSet<&String> = canonical.keys().collect();
    let ms_keys: BTreeSet<&String> = ms.keys().collect();
    for key in en_keys.difference(&ms_keys) {
        problems.push(format!("{key}: no Malay template"));
    }
    for key in ms_keys.difference(&en_keys) {
        problems.push(format!("{key}: Malay template without canonical key"));
    }
    for (key, entry) in canonical {
        let Some(en) = entry["en"].as_str() else {
            problems.push(format!("{key}: no English template"));
            continue;
        };
        let params: BTreeSet<String> = entry["params"]
            .as_array()
            .map(|p| {
                p.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if placeholder_set(en) != params {
            problems.push(format!("{key}: params differ from English placeholders"));
        }
        if let Some(text) = ms.get(key).and_then(|v| v.as_str()) {
            if placeholder_set(text) != params {
                problems.push(format!("{key}: Malay placeholders differ"));
            }
            if text == en {
                problems.push(format!("{key}: Malay template equals English"));
            }
        }
    }
    problems
}

#[test]
fn catalog_keys_and_placeholders_are_equal_in_both_languages() {
    let canonical = json("dict/messages.json");
    let ms = json("dict/lang/ms.json");
    let problems = catalog_problems(
        canonical["messages"].as_object().unwrap(),
        ms["messages"].as_object().unwrap(),
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(!canonical["messages"].as_object().unwrap().is_empty());
}

#[test]
fn catalog_checker_fails_closed() {
    let en = serde_json::json!({
        "a": {"en": "one {x}", "params": ["x"]},
        "b": {"en": "two", "params": []}
    });
    let en = en.as_object().unwrap();
    let ok = serde_json::json!({"a": "satu {x}", "b": "dua"});
    assert!(catalog_problems(en, ok.as_object().unwrap()).is_empty());
    let missing = serde_json::json!({"a": "satu {x}"});
    assert!(catalog_problems(en, missing.as_object().unwrap())
        .join("|")
        .contains("b: no Malay template"));
    let extra = serde_json::json!({"a": "satu {x}", "b": "dua", "c": "tiga"});
    assert!(catalog_problems(en, extra.as_object().unwrap())
        .join("|")
        .contains("c: Malay template without canonical key"));
    let drift = serde_json::json!({"a": "satu {y}", "b": "dua"});
    assert!(catalog_problems(en, drift.as_object().unwrap())
        .join("|")
        .contains("a: Malay placeholders differ"));
    let copy = serde_json::json!({"a": "satu {x}", "b": "two"});
    assert!(catalog_problems(en, copy.as_object().unwrap())
        .join("|")
        .contains("b: Malay template equals English"));
}

// ---------------------------------------------------------------------------
// 4. Diagnostic and CLI output sites
// ---------------------------------------------------------------------------

#[test]
fn m3_files_build_no_diagnostics_or_catalog_messages() {
    let mut offenders = Vec::new();
    for file in m3_files() {
        let code = strip_comments(&production_code(&file));
        for (index, line) in code.lines().enumerate() {
            for symbol in DIAGNOSTIC_SYMBOLS {
                if line.contains(symbol) {
                    offenders.push(format!("{file}:{}: {symbol}", index + 1));
                }
            }
        }
    }
    // A site that builds a diagnostic must instead be classified U/R with a catalog
    // key; none exists because every M3 file is class I (see the evidence test).
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}

#[test]
fn every_m3_output_site_is_classified() {
    let listed = listed_sites(&m3_record());
    let mut missing = Vec::new();
    for file in m3_files() {
        let code = strip_comments(&production_code(&file));
        for (index, line) in code.lines().enumerate() {
            let number = index + 1;
            let output = OUTPUT_MARKERS.iter().any(|m| line.contains(m));
            if output && !listed.get(&file).is_some_and(|l| l.contains(&number)) {
                missing.push(format!("{file}:{number}: {}", line.trim()));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn no_source_file_initialises_diagnostic_message_fields_with_prose() {
    let mut offenders = Vec::new();
    for file in rust_files_in("src") {
        let code = strip_comments(&production_code(&file));
        for (index, line) in code.lines().enumerate() {
            for field in ["message_ms:", "message_en:"] {
                if let Some(at) = line.find(field) {
                    let value = line[at + field.len()..].trim_start();
                    if value.starts_with('"') || value.starts_with("format!") {
                        offenders.push(format!("{file}:{}: {}", index + 1, line.trim()));
                    }
                }
            }
        }
    }
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}

// ---------------------------------------------------------------------------
// 5. Review state
// ---------------------------------------------------------------------------

#[test]
fn malay_review_is_complete_and_empty() {
    let review = json("dict/lang/ms.review.json");
    assert_eq!(review["language"], "ms");
    assert_eq!(review["status"], "REVIEWED");
    assert_eq!(review["pending"], serde_json::json!([]));
    let record = read("docs/governance/reviews/malay-review-w19-1.md");
    assert!(record.contains("W-19-1"));
}

// ---------------------------------------------------------------------------
// 6. Source-language enforcement
// ---------------------------------------------------------------------------

fn allowlist() -> BTreeSet<(String, String)> {
    read("tests/fixtures/nr3_allowlist.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (path, word) = l.split_once(':').unwrap_or_else(|| panic!("bad entry {l}"));
            (path.to_string(), word.to_lowercase())
        })
        .collect()
}

/// `(file, line, word)` for Malay words in literals (all of `src/`, lexer alias
/// rows excepted) and in comments (M3 files).
fn language_hits(list: &BTreeSet<String>) -> BTreeSet<(String, usize, String)> {
    let mut hits = BTreeSet::new();
    let m3 = m3_files();
    for file in rust_files_in("src") {
        let raw = production_code(&file);
        let stripped = strip_comments(&raw);
        for (line, text) in string_literals(&stripped) {
            let source = stripped.lines().nth(line - 1).unwrap_or("");
            if file == "src/lexer.rs" && is_alias_table_row(source) {
                continue;
            }
            for word in malay_hits(&text, list) {
                hits.insert((file.clone(), line, word));
            }
        }
        if m3.contains(&file) {
            for (index, line) in raw.lines().enumerate() {
                if let Some(at) = line.find("//") {
                    for word in malay_hits(&line[at..], list) {
                        hits.insert((file.clone(), index + 1, word));
                    }
                }
            }
        }
    }
    hits
}

#[test]
fn no_malay_in_src_literals_or_m3_comments_beyond_the_allow_list() {
    let list = malay_words();
    assert!(list.len() > 60);
    let allowed = allowlist();
    let hits = language_hits(&list);
    let offenders: Vec<String> = hits
        .iter()
        .filter(|(file, _, word)| !allowed.contains(&(file.clone(), word.clone())))
        .map(|(file, line, word)| format!("{file}:{line}: `{word}`"))
        .collect();
    assert!(
        offenders.is_empty(),
        "Malay in source:\n{}",
        offenders.join("\n")
    );
    let used: BTreeSet<(String, String)> = hits
        .iter()
        .map(|(f, _, w)| (f.clone(), w.clone()))
        .collect();
    let stale: Vec<String> = allowed
        .difference(&used)
        .map(|(f, w)| format!("{f}:{w}"))
        .collect();
    assert!(
        stale.is_empty(),
        "stale allow-list entries:\n{}",
        stale.join("\n")
    );
}

#[test]
fn allow_list_never_names_message_prose_files_or_missing_files() {
    for (file, _) in allowlist() {
        assert!(root().join(&file).is_file(), "{file}: no such file");
        assert!(
            file != "src/messages.rs" && file != "src/semantic_gate.rs",
            "{file}: catalog code takes no allow-list entries"
        );
    }
}

#[test]
fn language_checker_detects_malay_and_ignores_english() {
    let list = BTreeSet::from(["ralat".to_string(), "tidak".to_string()]);
    assert_eq!(malay_hits("A Ralat occurred", &list), vec!["ralat"]);
    assert!(malay_hits("plain English text", &list).is_empty());
    assert!(is_alias_table_row("(\"x\", TokenKind::Let),"));
    assert!(!is_alias_table_row("let x = \"y\";"));
}
