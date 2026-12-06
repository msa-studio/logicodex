//! Stage B PR-26b-2b (A26b2-1 Q26B2-15): structural check of
//! `docs/governance/stage-b-scalar-boundary-matrix.json`.
//!
//! The record must hold exactly one cell per `(type, boundary)` pair, and every
//! cell's `test` must name an existing `fn` in the named test file.
//!
//! PR-25 (A25-1 Q25-4): a `NOT_COVERED` cell is allowed only with a non-empty
//! `reason`, `owner_approved: true` and an `approved_by` amendment id that names
//! a file under `docs/governance/` (for example `A25-1`). Any other
//! `NOT_COVERED` cell fails the test. There are zero such cells today.

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const RECORD: &str = "docs/governance/stage-b-scalar-boundary-matrix.json";

const TYPES: [&str; 11] = [
    "Bool", "I8", "I16", "I32", "I64", "U8", "U16", "U32", "U64", "F32", "F64",
];
const BOUNDARIES: [&str; 8] = [
    "return",
    "parameter",
    "call_result",
    "local",
    "struct_field",
    "array_element",
    "option_payload",
    "result_payload",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn record() -> Value {
    serde_json::from_str(&fs::read_to_string(root().join(RECORD)).expect("read record"))
        .expect("parse record")
}

/// True when `id` is exactly an amendment identity (`A<digits>-<digits>`, as
/// written in A25-1: `"A25-1"`) and the approved amendment artifact for it
/// exists: `docs/governance/stage-b-pr<N>-amendment-<id lowercase>.md`
/// whose header names the same id in its title
/// and carries an `OWNER DECISION` status. A suffix match on any other file
/// does not count.
fn names_approved_amendment(id: &str) -> bool {
    let shape = id.strip_prefix('A').and_then(|rest| rest.split_once('-'));
    let Some((major, minor)) = shape else {
        return false;
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !digits(major) || !digits(minor) {
        return false;
    }
    let suffix = format!("-amendment-{}.md", id.to_ascii_lowercase());
    let dir = root().join("docs/governance");
    fs::read_dir(dir)
        .expect("read docs/governance")
        .any(|entry| {
            let name = entry.expect("entry").file_name();
            let name = name.to_string_lossy();
            let Some(prefix) = name.strip_suffix(&suffix) else {
                return false;
            };
            if !prefix.starts_with("stage-b-pr") {
                return false;
            }
            let text = fs::read_to_string(root().join("docs/governance").join(&*name))
                .expect("read amendment");
            let title_names_id = text
                .lines()
                .next()
                .is_some_and(|title| title.starts_with("# ") && title.contains(&format!("({id})")));
            let owner_decision = text
                .lines()
                .any(|l| l.starts_with("**Status:** OWNER DECISION"));
            title_names_id && owner_decision
        })
}

/// The Q25-4 rule for one `NOT_COVERED` cell; `Some(reason)` when it fails.
fn not_covered_violation(cell: &Value) -> Option<String> {
    if cell["reason"].as_str().unwrap_or("").is_empty() {
        return Some("NOT_COVERED needs a non-empty reason".to_string());
    }
    if cell["owner_approved"] != Value::Bool(true) {
        return Some("NOT_COVERED needs owner_approved true".to_string());
    }
    match cell["approved_by"].as_str() {
        Some(id) if names_approved_amendment(id) => None,
        other => Some(format!(
            "NOT_COVERED approved_by {other:?} is not an approved amendment under docs/governance/"
        )),
    }
}

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|v| v.as_str().expect("string"))
        .collect()
}

#[test]
fn header_and_axes_match_the_amendment() {
    let doc = record();
    assert_eq!(doc["schema_version"], 1);
    assert_eq!(doc["record"], "stage-b-scalar-boundary-matrix");
    assert_eq!(doc["authority"], "AUD2-07 (A19-2); A26b2-1 Q26B2-15");
    assert_eq!(strings(&doc["types"]), TYPES);
    assert_eq!(strings(&doc["boundaries"]), BOUNDARIES);
}

#[test]
fn every_type_boundary_pair_appears_exactly_once() {
    let doc = record();
    let cells = doc["cells"].as_array().expect("cells");
    assert_eq!(cells.len(), TYPES.len() * BOUNDARIES.len(), "88 cells");
    let mut seen = BTreeSet::new();
    for cell in cells {
        let ty = cell["type"].as_str().expect("type");
        let boundary = cell["boundary"].as_str().expect("boundary");
        assert!(TYPES.contains(&ty), "unknown type {ty}");
        assert!(
            BOUNDARIES.contains(&boundary),
            "unknown boundary {boundary}"
        );
        assert!(
            seen.insert((ty, boundary)),
            "duplicate cell ({ty}, {boundary})"
        );
    }
}

#[test]
fn every_cell_has_a_valid_status_and_an_existing_test() {
    let doc = record();
    for cell in doc["cells"].as_array().expect("cells") {
        let label = format!("({}, {})", cell["type"], cell["boundary"]);
        match cell["status"].as_str().expect("status") {
            "COVERED" | "REJECTED" => {}
            "NOT_COVERED" => {
                if let Some(problem) = not_covered_violation(cell) {
                    panic!("{label}: {problem}");
                }
            }
            other => panic!("{label}: unknown status {other}"),
        }
        let test = cell["test"].as_str().expect("test");
        let (file, name) = test.split_once("::").expect("`file::fn` test reference");
        let source = fs::read_to_string(root().join(file))
            .unwrap_or_else(|_| panic!("{label}: test file {file} missing"));
        assert!(
            source.contains(&format!("fn {name}(")),
            "{label}: `fn {name}` not found in {file}"
        );
    }
}

#[test]
fn not_covered_needs_reason_owner_approval_and_a_governance_amendment() {
    use serde_json::json;
    let ok = json!({"reason": "r", "owner_approved": true, "approved_by": "A25-1"});
    assert_eq!(not_covered_violation(&ok), None);
    let bad = [
        json!({"owner_approved": true, "approved_by": "A25-1"}),
        json!({"reason": "", "owner_approved": true, "approved_by": "A25-1"}),
        json!({"reason": "r", "owner_approved": false, "approved_by": "A25-1"}),
        json!({"reason": "r", "approved_by": "A25-1"}),
        json!({"reason": "r", "owner_approved": true}),
        json!({"reason": "r", "owner_approved": true, "approved_by": ""}),
        json!({"reason": "r", "owner_approved": true, "approved_by": "A99-9"}),
        json!({"reason": "r", "owner_approved": true, "approved_by": "A25"}),
        json!({"reason": "r", "owner_approved": true, "approved_by": "a25-1"}),
        json!({"reason": "r", "owner_approved": true, "approved_by": "1"}),
        json!({"reason": "r", "owner_approved": true, "approved_by": "pr25-amendment-a25-1"}),
        json!({"reason": "r", "owner_approved": true, "approved_by": "A25-1.md"}),
        json!({"reason": "r", "owner_approved": true, "approved_by": "-A25-1"}),
        json!({"reason": "r", "owner_approved": true, "approved_by": "A25-2"}),
    ];
    for cell in &bad {
        assert!(not_covered_violation(cell).is_some(), "{cell} must fail");
    }
}

#[test]
fn no_cell_is_not_covered_today() {
    let doc = record();
    let open = doc["cells"]
        .as_array()
        .expect("cells")
        .iter()
        .filter(|c| c["status"] == "NOT_COVERED")
        .count();
    assert_eq!(open, 0, "A25-1 approves no NOT_COVERED cell");
}
