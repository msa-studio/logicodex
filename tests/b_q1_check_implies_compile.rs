//! Stage B PR-25 (A25-1 Q25-3, Q25-6, Q25-10; A25-3; A25-4): B-Q1 through the
//! production CLI.
//!
//! For every program of the corpus and every target `t`, if `check --target t`
//! accepts the unit `u`, exactly one class applies. The class is computed from
//! the unit's lowered content (never its path or name):
//!
//! | class | predicate | required result |
//! |---|---|---|
//! | PROGRAM | lowering defines `main` | `compile --target t --emit-ir u` succeeds (native links) |
//! | ACTOR-PROGRAM | PROGRAM and `compile` fails with `cli.actor_runtime_unavailable` | `compile --profile actor --emit-ir u` succeeds, or a catalogued class-U rejection recorded per unit |
//! | TEST-FILE | tests and no `main` | `compile` fails with exactly `cli.compile_test_only_file`, and `test` does not fail to compile |
//! | LIBRARY-UNIT | no `main`, no tests | native: `compile --emit-ir --object-only` succeeds; freestanding/wasm: `compile --emit-ir` succeeds |
//!
//! Corpus (sorted): 1 `examples/**/*.ldx`; 2 `tests/fixtures/**/*.ldx`;
//! 3 `fuzz/regressions/**/*.ldx`; 4 the programs `tools/verify_stdlib_contracts.py
//! --emit-programs` generates for `lib/**/*.std.toml`; 5 generated programs
//! (`LOGICODEX_PROPERTY_CASES` cases); 6 the inline Bool set. Sources 1-4 and 6
//! run on native, freestanding and wasm; source 5 on native plus one seeded
//! other target.
//!
//! There is no exception list and no file allowlist: the permitted-failure set
//! is the closed const below, `cli.linker_failed` is never permitted, and the
//! known gaps record must stay empty.

#[path = "support/mod.inc"]
mod support;

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use support::corpus::{
    build_corpus, class_u_keys, cli, failure_classes, lower_file, rel, renders_key, root, scratch,
    Class, Item, C0_PATHS, INLINE_CHANNEL,
};
use support::{property_cases, property_seed};

/// A25-3 rule 2 / A25-4 §3: the only catalogued failures B-Q1 tolerates, and
/// only as the class trigger. `cli.linker_failed` is never permitted.
const PERMITTED_FAILURE_KEYS: [&str; 2] = [
    "cli.compile_test_only_file",
    "cli.actor_runtime_unavailable",
];

/// The seven committed stop-report units (A25-4 §2); the eighth, the reproducer
/// `native_no_main.ldx`, is deleted and is covered by `STOP_REPORT_INLINE`.
const STOP_REPORT_FILES: [&str; 7] = [
    "fuzz/regressions/parser/f-fuzz-001.ldx",
    "examples/poc/03-native/hello_native.ldx",
    "tests/fixtures/stdlib_contract_negatives/test.ldx",
    "tests/fixtures/stdlib_contract_negatives/text.ldx",
    "tests/fixtures/stdlib_contracts/negative/export_not_public.ldx",
    "tests/fixtures/stdlib_contracts/negative/missing_export.ldx",
    "tests/fixtures/stdlib_contracts/negative/test.ldx",
];

/// The deleted reproducer's content (F-ENTRY-001).
const STOP_REPORT_INLINE: &str = "function f() -> I64 begin\n    return 0;\nend\n";

#[derive(Default)]
struct Tally {
    /// (source, target, class label) -> count of units `check` accepted.
    classes: BTreeMap<(&'static str, &'static str, &'static str), usize>,
    /// (source, target) -> (accepted, rejected)
    counts: BTreeMap<(&'static str, &'static str), (usize, usize)>,
    /// (label, target) of programs `check` accepted.
    accepted: Vec<(String, &'static str)>,
    /// ACTOR-PROGRAM re-run results, recorded per unit.
    actor: Vec<String>,
    mismatches: Vec<String>,
}

fn out_path(work: &Path, at: usize) -> PathBuf {
    let dir = work.join(format!("out_{at}"));
    fs::create_dir_all(&dir).expect("out dir");
    dir.join("out")
}

fn compile_args(
    target: &'static str,
    object_only: bool,
    profile: Option<&'static str>,
) -> Vec<&'static str> {
    let mut args = vec!["compile", "--emit-ir", "--target", target];
    if object_only {
        args.push("--object-only");
    }
    if let Some(profile) = profile {
        args.extend(["--profile", profile]);
    }
    args
}

/// Runs one accepted unit through its class rule; returns (class label, actor
/// note, mismatch).
fn run_unit(
    item: &Item,
    class: Class,
    out: &Path,
) -> (&'static str, Option<String>, Option<String>) {
    let target = item.target;
    let permitted_hit = |text: &str, key: &str| {
        assert!(
            PERMITTED_FAILURE_KEYS.contains(&key),
            "{key} is not a permitted failure key"
        );
        renders_key(text, key)
    };
    let linker = |text: &str| renders_key(text, "cli.linker_failed");
    match class {
        Class::Program => {
            let (ok, text) = cli(&compile_args(target, false, None), &item.path, Some(out));
            if ok {
                return ("program", None, None);
            }
            if failure_classes(&text) == ["cli.actor_runtime_unavailable"] {
                let (ok, text) = cli(
                    &compile_args(target, false, Some("actor")),
                    &item.path,
                    Some(out),
                );
                if ok {
                    return (
                        "actor-program",
                        Some("actor profile compile: success".into()),
                        None,
                    );
                }
                let class_u = class_u_keys()
                    .into_iter()
                    .filter(|k| k != "cli.linker_failed")
                    .find(|k| renders_key(&text, k));
                if let (Some(key), false) = (class_u, linker(&text)) {
                    return (
                        "actor-program",
                        Some(format!("actor profile rejected: {key}")),
                        None,
                    );
                }
                return (
                    "actor-program",
                    None,
                    Some(format!(
                        "actor profile re-run failed outside class U:\n{text}"
                    )),
                );
            }
            (
                "program",
                None,
                Some(format!("PROGRAM compile failed:\n{text}")),
            )
        }
        Class::TestFile => {
            let (ok, text) = cli(&compile_args(target, false, None), &item.path, Some(out));
            // Structural: the failure classification is exactly the one permitted
            // key, with no other catalog key and no diagnostic code alongside.
            let only_test_file = failure_classes(&text) == ["cli.compile_test_only_file"];
            if ok || !only_test_file || !permitted_hit(&text, "cli.compile_test_only_file") {
                return (
                    "test-file",
                    None,
                    Some(format!(
                        "TEST-FILE compile must fail with cli.compile_test_only_file:\n{text}"
                    )),
                );
            }
            let (ok, text) = cli(&["test", "--target", target], &item.path, None);
            let fine = if target == "native" {
                ok || failure_classes(&text) == ["cli.test_failures"]
            } else {
                // `logicodex test` is hosted-Linux/native only by design.
                !ok && renders_key(&text, "cli.test_requires_hosted_linux")
            };
            if fine {
                ("test-file", None, None)
            } else {
                (
                    "test-file",
                    None,
                    Some(format!("`test` must run or report failures:\n{text}")),
                )
            }
        }
        Class::LibraryUnit => {
            let object_only = target == "native";
            let (ok, text) = cli(
                &compile_args(target, object_only, None),
                &item.path,
                Some(out),
            );
            if ok {
                ("library-unit", None, None)
            } else {
                (
                    "library-unit",
                    None,
                    Some(format!("LIBRARY-UNIT compile failed:\n{text}")),
                )
            }
        }
    }
}

#[test]
fn check_implies_compile_for_the_whole_corpus() {
    let started = Instant::now();
    let (seed, cases) = (property_seed(), property_cases());
    let work = scratch("bq1");
    let (items, examples) = build_corpus(&work);

    // Classes come from lowered content, once per unit.
    let classes: Mutex<HashMap<PathBuf, Result<Class, String>>> = Mutex::new(HashMap::new());
    let total = items.len();
    let next = AtomicUsize::new(0);
    let tally = Mutex::new(Tally::default());
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::SeqCst);
                let Some(item) = items.get(at) else { break };
                let (checked, _) = cli(&["check", "--target", item.target], &item.path, None);
                let mut class_label = "rejected";
                let mut note = None;
                let mut mismatch = None;
                if checked {
                    let class = {
                        let mut classes = classes.lock().expect("classes");
                        classes
                            .entry(item.path.clone())
                            .or_insert_with(|| lower_file(&item.path).map(|l| Class::of(&l)))
                            .clone()
                    };
                    match class {
                        Ok(class) => {
                            let out = out_path(&work, at);
                            let (label, n, m) = run_unit(item, class, &out);
                            class_label = label;
                            note = n;
                            mismatch = m;
                            let _ = fs::remove_dir_all(out.parent().expect("out dir"));
                        }
                        Err(e) => {
                            mismatch = Some(format!(
                                "check accepted but in-process lowering failed: {e}"
                            ))
                        }
                    }
                }
                let mut tally = tally.lock().expect("tally");
                let entry = tally.counts.entry((item.source, item.target)).or_default();
                if checked {
                    entry.0 += 1;
                    *tally
                        .classes
                        .entry((item.source, item.target, class_label))
                        .or_default() += 1;
                    tally.accepted.push((item.label.clone(), item.target));
                } else {
                    entry.1 += 1;
                }
                if let Some(note) = note {
                    tally
                        .actor
                        .push(format!("{} {} {note}", item.label, item.target));
                }
                if let Some(m) = mismatch {
                    tally.mismatches.push(format!(
                        "B-Q1 MISMATCH source={} target={} program={}\ncheck: accepted\n{m}{}",
                        item.source,
                        item.target,
                        item.label,
                        item.text
                            .as_ref()
                            .map(|t| format!("\nseed={seed}\n{t}"))
                            .unwrap_or_default()
                    ));
                }
            });
        }
    });
    let tally = tally.into_inner().expect("tally");

    println!(
        "b_q1: seed={seed} cases={cases} items={total} workers={workers} elapsed={:.1}s",
        started.elapsed().as_secs_f64()
    );
    println!("b_q1: source target accepted rejected");
    for ((source, target), (accepted, rejected)) in &tally.counts {
        println!("b_q1: {source} {target} {accepted} {rejected}");
    }
    println!("b_q1: class counts (accepted units): source target class count");
    for ((source, target, class), count) in &tally.classes {
        if *class != "rejected" {
            println!("b_q1: {source} {target} {class} {count}");
        }
    }
    let mut actor = tally.actor.clone();
    actor.sort();
    for line in &actor {
        println!("b_q1: actor-program {line}");
    }
    let _ = fs::remove_dir_all(&work);

    assert!(
        tally.mismatches.is_empty(),
        "{} B-Q1 mismatches (Q25-7: stop and report)\n{}",
        tally.mismatches.len(),
        tally.mismatches.join("\n----\n")
    );

    // Non-vacuity: PROGRAM (or ACTOR-PROGRAM) accepted units in sources 1, 4, 5
    // on every target, and check accepted at least one program there.
    for source in ["1-examples", "4-stdlib", "5-generated"] {
        for target in support::corpus::TARGETS {
            let (accepted, _) = tally
                .counts
                .get(&(source, target))
                .copied()
                .unwrap_or((0, 0));
            assert!(
                accepted > 0,
                "vacuous: no accepted {source} program on {target}"
            );
            let programs = ["program", "actor-program"]
                .iter()
                .map(|c| {
                    tally
                        .classes
                        .get(&(source, target, *c))
                        .copied()
                        .unwrap_or(0)
                })
                .sum::<usize>();
            assert!(
                programs > 0,
                "vacuous: no accepted PROGRAM in {source} on {target}"
            );
        }
    }

    // C0 presence: each path is in the walked set and accepted on native.
    let walked_rel: Vec<String> = examples.iter().map(|p| rel(p)).collect();
    for path in C0_PATHS {
        assert!(walked_rel.iter().any(|w| w == path), "C0 {path} not walked");
        assert!(
            tally
                .accepted
                .iter()
                .any(|(l, t)| l == path && *t == "native"),
            "C0 {path} not accepted by check on native"
        );
    }

    // The known lowering gaps record stays empty (a guard, not an exception list).
    let gaps: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root().join("docs/governance/stage-b-known-lowering-gaps.json"))
            .expect("read gaps record"),
    )
    .expect("parse gaps record");
    assert_eq!(
        gaps["gaps"].as_array().map(Vec::len),
        Some(0),
        "gaps must be empty"
    );
}

/// A25-4 §2: all eight stop-report units are LIBRARY-UNIT, decided by content.
#[test]
fn stop_report_units_are_library_units_by_content() {
    for path in STOP_REPORT_FILES {
        let lowered = lower_file(&root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(
            Class::of(&lowered),
            Class::LibraryUnit,
            "{path} must be a LIBRARY-UNIT"
        );
        assert!(!lowered.defines_main() && !lowered.has_tests(), "{path}");
    }
    let dir = scratch("stop_report");
    let inline = dir.join("native_no_main.ldx");
    fs::write(&inline, STOP_REPORT_INLINE).expect("write inline reproducer");
    let lowered = lower_file(&inline).expect("lower reproducer content");
    assert_eq!(
        Class::of(&lowered),
        Class::LibraryUnit,
        "reproducer content"
    );
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(STOP_REPORT_FILES.len() + 1, 8);
}

/// The closed permitted-failure set is exactly the two A25-4 keys.
#[test]
fn permitted_failure_set_is_closed() {
    assert_eq!(
        PERMITTED_FAILURE_KEYS,
        [
            "cli.compile_test_only_file",
            "cli.actor_runtime_unavailable"
        ]
    );
    assert!(!PERMITTED_FAILURE_KEYS.contains(&"cli.linker_failed"));
}

/// TEST-FILE failure is classified structurally: the real failure is exactly
/// `[cli.compile_test_only_file]`, and any extra catalog key or diagnostic code
/// alongside it is a different classification.
#[test]
fn test_file_failure_classification_is_exact() {
    let dir = scratch("test_file_exact");
    let path = dir.join("test_file.ldx");
    fs::write(&path, "test function passes() -> I64 begin return 0; end\n")
        .expect("write test file");
    let (ok, text) = cli(
        &["compile", "--target", "native"],
        &path,
        Some(&dir.join("o")),
    );
    assert!(!ok);
    assert_eq!(
        failure_classes(&text),
        ["cli.compile_test_only_file"],
        "{text}"
    );
    let with_code = format!("{text}\ncode: UseAfterMove\n");
    assert_ne!(failure_classes(&with_code), ["cli.compile_test_only_file"]);
    let _ = fs::remove_dir_all(&dir);
}

/// The corpus has no accepted TEST-FILE or ACTOR-PROGRAM unit, so the two class
/// rules are exercised here on inline units through the same `run_unit`.
#[test]
fn test_file_and_actor_program_rules_hold_on_inline_units() {
    let dir = scratch("inline_classes");
    let units = [
        (
            "test_file.ldx",
            "test function passes() -> I64 begin return 0; end\n",
            Class::TestFile,
            "test-file",
        ),
        (
            "actor_program.ldx",
            "ACTOR worker(ch: Channel<Sender, Receiver, I64>, n: I64) MULA\n    ch.send(n);\nTAMAT\nfunction main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n    SPAWN worker(ch, 41);\n    let got: I64 = ch.recv();\n    PAPAR got;\n    JOIN worker;\n    return 0;\nend\n",
            Class::Program,
            "actor-program",
        ),
    ];
    for (name, text, class, label) in units {
        let path = dir.join(name);
        fs::write(&path, text).expect("write inline unit");
        let item = Item {
            source: "inline-class",
            label: name.to_string(),
            path: path.clone(),
            target: "native",
            text: None,
        };
        let (checked, out) = cli(&["check", "--target", "native"], &path, None);
        assert!(checked, "{name} must pass check\n{out}");
        let lowered = lower_file(&path).expect("lower inline unit");
        assert_eq!(Class::of(&lowered), class, "{name}");
        let (got, note, mismatch) = run_unit(&item, class, &dir.join("out"));
        assert_eq!(mismatch, None, "{name}");
        assert_eq!(got, label, "{name}");
        println!("b_q1: inline {name} -> {got} {note:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

/// A26b4-1: inline actor programs over every channel operation. Accepted ones
/// pass `check` and compile with `--profile actor`; rejected ones fail `check`,
/// so no `check`-accepted program can fail at link (the pre-A26b4-1 hole).
#[test]
fn channel_operation_programs_hold_b_q1_on_inline_units() {
    let dir = scratch("inline_channel_ops");
    let accepted = INLINE_CHANNEL
        .into_iter()
        .enumerate()
        .map(|(index, text)| (format!("chan_{index}.ldx"), text.to_string()))
        .collect::<Vec<_>>();
    for (name, text) in &accepted {
        let path = dir.join(name);
        fs::write(&path, text).expect("write inline unit");
        let (checked, out) = cli(&["check", "--target", "native"], &path, None);
        assert!(checked, "{name} must pass check\n{out}");
        let item = Item {
            source: "inline-channel",
            label: name.to_string(),
            path: path.clone(),
            target: "native",
            text: None,
        };
        let lowered = lower_file(&path).expect("lower inline unit");
        let class = Class::of(&lowered);
        let (got, note, mismatch) = run_unit(&item, class, &dir.join("out"));
        assert_eq!(mismatch, None, "{name}: {got} {note:?}");
    }
    let head = "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n";
    let rejected = [
        ("chan_try_send.ldx", format!("{head}    let r = ch.try_send(1);\n    return 0;\nend\n")),
        ("chan_try_recv.ldx", format!("{head}    let r = ch.try_recv();\n    return 0;\nend\n")),
        ("chan_timeout_recv.ldx", format!("{head}    let r = ch.timeout_recv(10);\n    return 0;\nend\n")),
        ("chan_send_i32.ldx", format!("{head}    let v: I32 = 7i32;\n    ch.send(v);\n    return 0;\nend\n")),
        ("chan_send_f64.ldx", format!("{head}    let v: F64 = 1.5;\n    ch.send(v);\n    return 0;\nend\n")),
        ("chan_send_bool.ldx", format!("{head}    let v: Bool = true;\n    ch.send(v);\n    return 0;\nend\n")),
        ("chan_msg_i32.ldx", "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I32> = Channel::baru(1);\n    return 0;\nend\n".to_string()),
    ];
    for (name, text) in &rejected {
        let path = dir.join(name);
        fs::write(&path, text).expect("write inline unit");
        let (checked, out) = cli(&["check", "--target", "native"], &path, None);
        assert!(!checked, "{name} must be rejected by check\n{out}");
    }
    let _ = fs::remove_dir_all(&dir);
}
