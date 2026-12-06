//! Stage B PR-26b-2b (A26b2-1 Q26B2-15): structural check of
//! `docs/governance/stage-b-scalar-boundary-matrix.json`.
//!
//! The record must hold exactly one cell per `(type, boundary)` pair, and every
//! cell's `test` must name an existing `fn` in the named test file. A
//! `NOT_COVERED` cell needs a reason and `owner_approved: false`; this test does
//! not fail on `NOT_COVERED` (that check belongs to PR-25).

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
                let reason = cell["reason"].as_str().unwrap_or("");
                assert!(!reason.is_empty(), "{label}: NOT_COVERED needs a reason");
                assert_eq!(
                    cell["owner_approved"],
                    Value::Bool(false),
                    "{label}: NOT_COVERED needs owner_approved false"
                );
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
