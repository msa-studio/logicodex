//! MOD-01 pre-move equivalence harness. `cargo test --test mod_bc_equivalence`
//! runs only the deterministic unit tests. The baseline capture is the ignored
//! `mod_bc_capture` test driven by `scripts/dev/mod_bc_baseline.sh`:
//!
//! `MOD_BC_MODE=record|verify MOD_BC_OUTPUT=/abs/records.jsonl [MOD_BC_KEEP=/abs/dir]
//!  cargo test --test mod_bc_equivalence -- --ignored mod_bc_capture`

/// Dependency-free FIPS 180-4 SHA-256.
pub mod sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    pub fn hex(data: &[u8]) -> String {
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let mut msg = data.to_vec();
        msg.push(0x80);
        while msg.len() % 64 != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
        for chunk in msg.chunks(64) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let mut v = h;
            for i in 0..64 {
                let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
                let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
                let t1 = v[7]
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
                let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
                let t2 = s0.wrapping_add(maj);
                v = [
                    t1.wrapping_add(t2),
                    v[0],
                    v[1],
                    v[2],
                    v[3].wrapping_add(t1),
                    v[4],
                    v[5],
                    v[6],
                ];
            }
            for i in 0..8 {
                h[i] = h[i].wrapping_add(v[i]);
            }
        }
        h.iter().map(|x| format!("{x:08x}")).collect()
    }
}

#[path = "support/mod_bc_capture.inc"]
mod mod_bc_capture;

use mod_bc_capture::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn load_spec() -> Spec {
    let text = fs::read_to_string(root().join("research/mod_bc/corpus-spec.json"))
        .expect("corpus-spec.json");
    serde_json::from_str(&text).expect("spec schema")
}

fn tool(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Pinned LLVM identity; anything else is BLOCKED, never PASS.
fn require_llvm() -> Result<String, String> {
    let lock: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root().join("toolchain/llvm.lock.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let want = lock["llvm_version"]
        .as_str()
        .ok_or("lock: llvm_version")?
        .to_string();
    let cfg = std::env::var("LLVM_CONFIG_PATH")
        .map_err(|_| "BLOCKED: LLVM_CONFIG_PATH unset".to_string())?;
    let got = tool(&cfg, &["--version"]).map_err(|e| format!("BLOCKED: {e}"))?;
    if got != want {
        return Err(format!("BLOCKED: llvm-config {got} != pinned {want}"));
    }
    Ok(got)
}

fn base(row: &Row) -> Record {
    Record {
        schema: SCHEMA.into(),
        lane: row.lane.clone(),
        path: row.path.clone(),
        command_variant: row.command_variant.clone(),
        language: row.language.clone(),
        target: row.target.clone(),
        grants: row.grants.clone(),
        stdin_sha256: row.stdin_sha256.clone(),
        expected_class: row.expected_class.clone(),
        result_class: "success".into(),
        phase: "-".into(),
        status: "OK".into(),
        na_code: None,
        exit_code: None,
        stdout: None,
        stderr: None,
        diagnostics: Vec::new(),
        gate_proof: None,
        normalization: NORMALIZATION.into(),
    }
}

fn class_of(g: &Gate) -> (&'static str, &'static str) {
    match g {
        Gate::Success => ("success", "success"),
        Gate::Lexical(_) => ("lexical_rejection", "lexical"),
        Gate::Parse(_) => ("parse_rejection", "parse"),
        Gate::Hir(_) => ("semantic_rejection", "hir_lowering"),
        Gate::Semantic(_) => ("semantic_rejection", "semantic_gate"),
        Gate::Other(_) => ("harness_error", "-"),
    }
}

fn oracle_list(row: &Row, key: &str) -> Vec<String> {
    row.oracle[key]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn capture_row(ctx: &Ctx, row: &Row, idx: usize, proof: &'static str) -> Result<Record, String> {
    let mut rec = base(row);
    if row.expected_class == "not_applicable" {
        rec.status = "NOT_APPLICABLE".into();
        rec.result_class = "not_applicable".into();
        rec.na_code = row.na_code.clone();
        return Ok(rec);
    }
    let rel = row.path.as_str();
    let file = ctx.root.join(rel);
    let dir = ctx.scratch.join(format!("r{idx}"));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let n = |b: &[u8]| ctx.norm.payload(b, rel);
    let want_status = |out: &Out, ok: bool| -> Result<(), String> {
        if (out.code == 0) != ok {
            Err(format!(
                "unexpected compiler status {} for {:?}\n{}",
                out.code,
                row_key(row),
                String::from_utf8_lossy(&out.stderr)
            ))
        } else {
            Ok(())
        }
    };
    match row.lane.as_str() {
        "tokens" => {
            let out = ctx.cli(&["--lang", "both", "tokens", rel], b"", 60)?;
            let lexical = row.expected_class == "lexical_rejection";
            want_status(&out, !lexical)?;
            rec.exit_code = Some(out.code);
            rec.result_class = row.expected_class.clone();
            rec.phase = row.phase.clone();
            rec.status = if lexical { "REJECTED" } else { "OK" }.into();
            rec.stdout = Some(n(&out.stdout)?);
            rec.stderr = Some(n(&out.stderr)?);
        }
        "ast" | "hir" => {
            let source = fs::read_to_string(&file).map_err(|e| e.to_string())?;
            let text = if row.lane == "ast" {
                match lex_parse(&source) {
                    Ok(p) => format!("{p:#?}"),
                    Err(g) => return Err(format!("ast lane rejected {rel}: {}", class_of(&g).1)),
                }
            } else {
                match lower(&file, &source) {
                    Ok(l) => format!("{:#?}", l.module.module),
                    Err(g) => return Err(format!("hir lane rejected {rel}: {}", class_of(&g).1)),
                }
            };
            ctx.keep(row, "dump.txt", &text);
            rec.stdout = Some(n(text.as_bytes())?);
        }
        "gate_check" => {
            let gate = gate_check(&file, &row.target, &row.grants);
            let (class, phase) = class_of(&gate);
            let diags = match &gate {
                Gate::Lexical(d) | Gate::Parse(d) | Gate::Hir(d) | Gate::Semantic(d) => d
                    .iter()
                    .enumerate()
                    .map(|(i, d)| gate_diag_rec(d, i as u32, rel, class))
                    .collect(),
                Gate::Other(m) => return Err(format!("gate_check harness error for {rel}: {m}")),
                _ => Vec::new(),
            };
            if class != row.expected_class
                || (row.phase != "-" && phase != row.phase && class != "success")
            {
                return Err(format!(
                    "gate_check {rel}: observed {class}/{phase}, spec {}/{}",
                    row.expected_class, row.phase
                ));
            }
            let codes = oracle_list(row, "codes");
            // The oracle names internal categories; the records carry LDX codes.
            let categories: Vec<String> = match &gate {
                Gate::Hir(d) | Gate::Semantic(d) => {
                    d.iter().map(|d| format!("{:?}", d.code)).collect()
                }
                _ => Vec::new(),
            };
            if !codes.is_empty() && codes != categories {
                return Err(format!(
                    "gate_check {rel}: diagnostic codes differ from oracle {codes:?}"
                ));
            }
            rec.result_class = class.into();
            rec.phase = phase.into();
            rec.status = if class == "success" { "OK" } else { "REJECTED" }.into();
            rec.diagnostics = diags;
            rec.gate_proof = Some(proof.into());
        }
        "check" => {
            let mut args = vec![
                "--lang",
                row.language.as_str(),
                "check",
                "--target",
                row.target.as_str(),
            ];
            let grants = row.grants.join(",");
            if !grants.is_empty() {
                args.extend(["--grant", grants.as_str()]);
            }
            args.push(rel);
            let out = ctx.cli(&args, b"", 60)?;
            let ok = row.expected_class == "success";
            want_status(&out, ok)?;
            let err_text = ctx.norm.n1(&out.stderr, rel)?;
            // Row phase, not an empty diagnostics list, marks a lexer or parser rejection.
            let class = match row.phase.as_str() {
                _ if ok => "success",
                "lexical" | "parse" => "text_rejection",
                _ => "semantic_rejection",
            };
            let mut diags = if ok {
                Vec::new()
            } else {
                parse_cli_diags(&err_text, rel, class)?
            };
            let phase = if ok { "success" } else { row.phase.as_str() };
            let spans = oracle_list(row, "spans");
            let got: Vec<String> = diags
                .iter()
                .map(|d| {
                    format!(
                        "{}:{}-{}:{}",
                        d.start_line, d.start_col, d.end_line, d.end_col
                    )
                })
                .collect();
            if !spans.is_empty()
                && got.iter().map(|s| s.replace("-", "-")).collect::<Vec<_>>() != spans
            {
                return Err(format!(
                    "check {rel}: spans {got:?} differ from oracle {spans:?}"
                ));
            }
            for d in &mut diags {
                let text = d.message_ms.take();
                match row.language.as_str() {
                    "ms" => d.message_ms = text,
                    "en" => d.message_en = text,
                    _ => (d.message_ms, d.message_en) = (text.clone(), text),
                }
            }
            rec.exit_code = Some(out.code);
            rec.result_class = class.into();
            rec.phase = phase.into();
            rec.status = if ok { "OK" } else { "REJECTED" }.into();
            rec.stdout = Some(n(&out.stdout)?);
            rec.stderr = Some(n(&out.stderr)?);
            rec.diagnostics = diags;
        }
        "ir" | "nm" | "run" => {
            let obj = dir.join("OUT.o");
            let exe = dir.join("OUT");
            let (obj_s, exe_s) = (
                obj.to_string_lossy().to_string(),
                exe.to_string_lossy().to_string(),
            );
            let object_mode = row.lane != "run";
            let args: Vec<&str> = if object_mode {
                vec![
                    "--lang",
                    "both",
                    "compile",
                    "--target",
                    &row.target,
                    "--profile",
                    "std",
                    "--object-only",
                    "--emit-ir",
                    "-o",
                    &obj_s,
                    rel,
                ]
            } else {
                vec![
                    "--lang",
                    "both",
                    "compile",
                    "--target",
                    "native",
                    "--profile",
                    "std",
                    "-o",
                    &exe_s,
                    rel,
                ]
            };
            let out = ctx.cli(&args, b"", 180)?;
            want_status(&out, true)?;
            rec.exit_code = Some(out.code);
            // Linker warnings name random temp files; only program output is run evidence.
            if object_mode {
                rec.stderr = Some(n(&out.stderr)?);
            }
            match row.lane.as_str() {
                "ir" => {
                    let ll = [dir.join("OUT.ll"), dir.join("OUT.o.ll")]
                        .into_iter()
                        .find(|p| p.exists())
                        .ok_or_else(|| format!("missing IR output for {rel}"))?;
                    let bytes = fs::read(ll).map_err(|e| e.to_string())?;
                    ctx.keep(row, "ir.ll", &String::from_utf8_lossy(&bytes));
                    rec.stdout = Some(n(&bytes)?);
                }
                "nm" => {
                    let o = ctx.exec(Path::new("nm"), &["-u".into(), obj_s.clone()], b"", 60)?;
                    want_status(&o, true)?;
                    let mut lines: Vec<String> = ctx
                        .norm
                        .n1(&o.stdout, rel)?
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .collect();
                    lines.sort();
                    lines.dedup();
                    rec.stdout = Some(payload_of(&lines.join("\n")));
                }
                _ => {
                    if !exe.exists() {
                        return Err(format!("missing executable for {rel}"));
                    }
                    let ran = ctx.exec(
                        Path::new("timeout"),
                        &["--kill-after=5s".into(), "15s".into(), exe_s.clone()],
                        row.stdin_text.as_bytes(),
                        30,
                    )?;
                    if Some(ran.code) != row.run_status {
                        return Err(format!(
                            "run {rel}: exit {} != spec {:?}",
                            ran.code, row.run_status
                        ));
                    }
                    rec.exit_code = Some(ran.code);
                    rec.stdout = Some(n(&ran.stdout)?);
                    rec.stderr = Some(n(&ran.stderr)?);
                }
            }
        }
        "help" => {
            let sub = row.command_variant.strip_prefix("sub:");
            let mut args = vec!["help"];
            args.extend(sub);
            let out = ctx.cli(&args, b"", 30)?;
            want_status(&out, true)?;
            rec.exit_code = Some(out.code);
            rec.stdout = Some(n(&out.stdout)?);
            rec.stderr = Some(n(&out.stderr)?);
        }
        other => return Err(format!("unknown lane {other}")),
    }
    Ok(rec)
}

fn capture_all(
    spec: &Spec,
    label: &str,
    keep: Option<PathBuf>,
) -> Result<Vec<Record>, Vec<String>> {
    let root = root();
    let scratch = std::env::temp_dir().join(format!("mod_bc_{}_{label}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).map_err(|e| vec![e.to_string()])?;
    let proof = cli_wiring_proof(
        &fs::read_to_string(root.join("src/cli/mod.rs")).map_err(|e| vec![e.to_string()])?,
        &fs::read_to_string(root.join("src/driver.rs")).map_err(|e| vec![e.to_string()])?,
    )
    .map_err(|e| vec![e])?;
    let ctx = Ctx {
        norm: Norm {
            root: root.to_string_lossy().into(),
            scratch: scratch.to_string_lossy().into(),
        },
        bin: PathBuf::from(env!("CARGO_BIN_EXE_logicodex")),
        root,
        scratch: scratch.clone(),
        keep,
    };
    let (mut records, mut errors) = (Vec::new(), Vec::new());
    for (i, row) in spec.invocations.iter().enumerate() {
        match capture_row(&ctx, row, i, proof) {
            Ok(r) => records.push(r),
            Err(e) => errors.push(format!(
                "{}/{}/{}/{}: {e}",
                row.path, row.lane, row.language, row.target
            )),
        }
    }
    let gates: BTreeMap<_, _> = records
        .iter()
        .filter(|r| r.lane == "gate_check")
        .map(|r| ((r.path.clone(), r.target.clone(), r.grants.clone()), r))
        .collect();
    for c in records
        .iter()
        .filter(|r| r.lane == "check" && r.status != "NOT_APPLICABLE")
    {
        match gates.get(&(c.path.clone(), c.target.clone(), c.grants.clone())) {
            Some(g) => errors.extend(compare_cli_gate(c, g)),
            None => errors.push(format!("check row without gate_check twin: {}", c.path)),
        }
    }
    let _ = fs::remove_dir_all(&scratch);
    if errors.is_empty() {
        Ok(records)
    } else {
        Err(errors)
    }
}

#[test]
#[ignore]
fn mod_bc_capture() {
    let mode = std::env::var("MOD_BC_MODE").expect("MOD_BC_MODE=record|verify");
    assert!(
        mode == "record" || mode == "verify",
        "MOD_BC_MODE must be record or verify"
    );
    let output = PathBuf::from(std::env::var("MOD_BC_OUTPUT").expect("MOD_BC_OUTPUT"));
    assert!(output.is_absolute(), "MOD_BC_OUTPUT must be absolute");
    let keep = std::env::var("MOD_BC_KEEP").ok().map(PathBuf::from);
    let llvm = require_llvm().unwrap_or_else(|e| panic!("{e}"));
    let spec = load_spec();
    let tree = read_tree(&root(), &spec.roots).unwrap();
    validate_spec(&spec, &tree).unwrap_or_else(|e| panic!("{e}"));
    let first = capture_all(&spec, "a", keep)
        .unwrap_or_else(|e| panic!("capture failed:\n{}", e.join("\n")));
    let second = capture_all(&spec, "b", None)
        .unwrap_or_else(|e| panic!("second capture failed:\n{}", e.join("\n")));
    let (a, b) = (
        canonical_jsonl(&first).unwrap(),
        canonical_jsonl(&second).unwrap(),
    );
    if a != b {
        let diff: Vec<String> = first
            .iter()
            .zip(&second)
            .filter(|(x, y)| x != y)
            .map(|(x, _)| format!("{:?}", record_key(x)))
            .collect();
        panic!("NONDETERMINISTIC capture not explained by N1: {diff:?}");
    }
    let corpus = manifest(&spec, &tree).unwrap();
    let env = Env {
        schema: "mod-bc-env-v1",
        source_revision: std::env::var("MOD_BC_SOURCE_REV").expect("MOD_BC_SOURCE_REV"),
        harness_revision: std::env::var("MOD_BC_HARNESS_REV").expect("MOD_BC_HARNESS_REV"),
        corpus_manifest_sha256: sha256::hex(corpus.as_bytes()),
        toolchain_identity: format!(
            "{}; {}; llvm {llvm}",
            tool("rustc", &["-V"]).unwrap_or_default(),
            tool("cargo", &["-V"]).unwrap_or_default()
        ),
        target_triple: tool("rustc", &["-vV"])
            .unwrap_or_default()
            .lines()
            .find_map(|l| l.strip_prefix("host: ").map(String::from))
            .unwrap_or_default(),
        normalization_version: NORMALIZATION,
    };
    let dir = output.parent().expect("output dir");
    fs::write(dir.join("corpus.json"), corpus).unwrap();
    fs::write(
        dir.join("env.json"),
        serde_json::to_string_pretty(&env).unwrap() + "\n",
    )
    .unwrap();
    fs::write(&output, a).unwrap();
}

// ------------------------------------------------------------ unit tests
fn norm() -> Norm {
    Norm {
        root: "/repo/root".into(),
        scratch: "/scratch/run1".into(),
    }
}

fn rec(lane: &str, path: &str) -> Record {
    let mut r = base(&Row {
        path: path.into(),
        lane: lane.into(),
        command_variant: "default".into(),
        language: "-".into(),
        target: "-".into(),
        grants: vec![],
        stdin_sha256: sha256::hex(b""),
        stdin_text: String::new(),
        category: "x".into(),
        expected_class: "success".into(),
        phase: "-".into(),
        oracle: serde_json::json!({}),
        na_code: None,
        na_reason: None,
        command: String::new(),
        performance: false,
        run_status: None,
    });
    r.exit_code = Some(0);
    r
}

#[test]
fn sha256_known_answers() {
    assert_eq!(
        sha256::hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256::hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256::hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    assert_eq!(
        sha256::hex(&vec![b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn n1_normalizes_newlines_paths_anchors_and_whitespace() {
    let n = norm();
    let raw = b"code: UnknownName\r\nspan: file 0:2:5-2:16  \r\n/repo/root/lib/a and /scratch/run1/x\t\rend";
    let out = n.n1(raw, "lib/a.ldx").unwrap();
    assert_eq!(
        out,
        "code: UnknownName\nspan: lib/a.ldx:2:5-2:16\n<ROOT>/lib/a and <SCRATCH>/x\nend"
    );
    assert_eq!(
        n.n1(b"x [file 3:1:1-1:2]", "p.ldx").unwrap(),
        "x [p.ldx:1:1-1:2]"
    );
}

#[test]
fn n1_fails_closed() {
    let n = norm();
    assert!(n
        .n1(&[0xff, 0xfe], "a")
        .unwrap_err()
        .contains("malformed UTF-8"));
    assert!(n
        .n1(b"at /tmp/volatile/1", "a")
        .unwrap_err()
        .contains("volatile"));
    assert!(parse_cli_diags("code: X\nno span", "a.ldx", "c").is_err());
    assert!(parse_cli_diags("code: X\nspan: file 0:1:1", "a.ldx", "c").is_err());
}

#[test]
fn n1_ir_only_normalizes_module_id_and_source_filename() {
    let n = norm();
    let ir = "; ModuleID = '/repo/root/examples/a.ldx'\nsource_filename = \"/scratch/run1/a.ldx\"\n  %1 = add i64 %0, 1\n";
    let out = n.n1(ir.as_bytes(), "examples/a.ldx").unwrap();
    assert!(
        out.starts_with("; ModuleID = 'examples/a.ldx'\nsource_filename = \"examples/a.ldx\"\n")
    );
    let swapped = ir.replace("add i64 %0, 1", "add i64 %1, 1");
    assert_ne!(
        out,
        n.n1(swapped.as_bytes(), "examples/a.ldx").unwrap(),
        "SSA/instruction edits stay detectable"
    );
}

#[test]
fn n1_keeps_diagnostics_hir_and_record_order_detectable() {
    let n = norm();
    let a = parse_cli_diags(
        "code: A\nspan: f.ldx:1:1-1:2\nm1\ncode: B\nspan: f.ldx:2:1-2:2\nm2",
        "f.ldx",
        "c",
    )
    .unwrap();
    let b = parse_cli_diags(
        "code: B\nspan: f.ldx:2:1-2:2\nm2\ncode: A\nspan: f.ldx:1:1-1:2\nm1",
        "f.ldx",
        "c",
    )
    .unwrap();
    assert_ne!(a, b);
    let c = parse_cli_diags(
        "code: A\nspan: f.ldx:1:2-1:3\nm1\ncode: B\nspan: f.ldx:2:1-2:2\nm2",
        "f.ldx",
        "c",
    )
    .unwrap();
    assert_ne!(a[0], c[0], "span change is detectable");
    assert_ne!(
        n.n1(b"Item(A)\nItem(B)", "f").unwrap(),
        n.n1(b"Item(B)\nItem(A)", "f").unwrap()
    );
}

#[test]
fn canonical_json_is_deterministic_and_ordered() {
    let mut a = rec("ast", "a.ldx");
    a.stdout = Some(payload_of("x"));
    let b = rec("hir", "a.ldx");
    let one = canonical_jsonl(&[a.clone(), b.clone()]).unwrap();
    assert_eq!(one, canonical_jsonl(&[a.clone(), b.clone()]).unwrap());
    assert!(one.starts_with("{\"schema\":\"mod-bc-record-v1\",\"lane\":\"ast\",\"path\":\"a.ldx\""));
    assert!(canonical_jsonl(&[b.clone(), a.clone()])
        .unwrap_err()
        .contains("ORDER"));
    assert!(canonical_jsonl(&[a.clone(), a])
        .unwrap_err()
        .contains("ORDER"));
}

#[test]
fn schema_and_not_applicable_validation() {
    let mut r = rec("ast", "a.ldx");
    r.status = "NOT_APPLICABLE".into();
    assert!(validate_records(&[r.clone()])
        .unwrap_err()
        .contains("NOT_APPLICABLE"));
    r.na_code = Some("NA-WHATEVER".into());
    assert!(validate_records(&[r.clone()]).is_err());
    r.na_code = Some("NA-NO-MAIN".into());
    assert!(validate_records(&[r.clone()]).is_ok());
    r.schema = "other".into();
    assert!(validate_records(&[r]).unwrap_err().contains("SCHEMA"));
}

#[test]
fn live_spec_validates_against_tree_and_perf_rows() {
    let spec = load_spec();
    let tree = read_tree(&root(), &spec.roots).unwrap();
    validate_spec(&spec, &tree).unwrap();
    assert_eq!(spec.performance_units.len(), 11);
}

#[test]
fn manifest_drift_is_detected_and_restored() {
    let spec = load_spec();
    let tree = read_tree(&root(), &spec.roots).unwrap();
    let mut extra = tree.clone();
    extra.insert("examples/unlisted.ldx".into(), vec![]);
    assert!(validate_spec(&spec, &extra)
        .unwrap_err()
        .starts_with("MANIFEST-DRIFT"));
    let mut missing = tree.clone();
    missing.remove("examples/00_sanity.ldx");
    assert!(validate_spec(&spec, &missing)
        .unwrap_err()
        .starts_with("MANIFEST-DRIFT"));
    let mut corrupt = spec.clone();
    corrupt
        .invocations
        .retain(|r| r.path != "examples/00_sanity.ldx");
    assert!(validate_spec(&corrupt, &tree).is_err());
    let mut dup = spec.clone();
    dup.invocations.push(dup.invocations[0].clone());
    assert!(
        validate_spec(&dup, &tree)
            .unwrap_err()
            .contains("duplicate")
            || validate_spec(&dup, &tree).unwrap_err().contains("order")
    );
    let mut perf = spec.clone();
    perf.invocations
        .iter_mut()
        .find(|r| r.performance)
        .unwrap()
        .performance = false;
    assert!(validate_spec(&perf, &tree)
        .unwrap_err()
        .contains("performance"));
    let mut na = spec.clone();
    let row = na
        .invocations
        .iter_mut()
        .find(|r| r.na_code.is_some())
        .unwrap();
    row.na_code = Some("NA-INVENTED".into());
    assert!(validate_spec(&na, &tree)
        .unwrap_err()
        .contains("NOT_APPLICABLE"));
    validate_spec(&spec, &tree).unwrap();
    assert_eq!(
        manifest(&spec, &tree).unwrap(),
        manifest(&spec, &tree).unwrap()
    );
}

fn diag(code: &str, span: (u32, u32, u32, u32), sev: Option<&str>) -> DiagRec {
    DiagRec {
        result_class: "semantic_rejection".into(),
        code: code.into(),
        severity: sev.map(String::from),
        occurrence: 0,
        path: "f.ldx".into(),
        start_line: span.0,
        start_col: span.1,
        end_line: span.2,
        end_col: span.3,
        message_ms: Some("ms".into()),
        message_en: Some("en".into()),
    }
}

fn pair(lang: &str) -> (Record, Record) {
    let mut gate = rec("gate_check", "f.ldx");
    gate.status = "REJECTED".into();
    gate.result_class = "semantic_rejection".into();
    gate.phase = "semantic_gate".into();
    gate.diagnostics = vec![diag("TypeMismatch", (1, 1, 1, 2), Some("Error"))];
    let mut cli = rec("check", "f.ldx");
    cli.language = lang.into();
    cli.exit_code = Some(1);
    cli.status = "REJECTED".into();
    cli.result_class = "semantic_rejection".into();
    let mut d = diag("TypeMismatch", (1, 1, 1, 2), None);
    d.message_ms = Some(match lang {
        "ms" => "ms".into(),
        "en" => "en".into(),
        _ => "ms / en".into(),
    });
    d.message_en = None;
    cli.diagnostics = vec![d];
    (cli, gate)
}

#[test]
fn cli_gate_projection_and_severity_rule() {
    for lang in ["ms", "en", "both"] {
        let (cli, gate) = pair(lang);
        assert_eq!(
            compare_cli_gate(&cli, &gate),
            Vec::<String>::new(),
            "{lang}"
        );
    }
    let (mut cli, gate) = pair("en");
    cli.diagnostics[0].severity = Some("Error".into());
    assert!(
        compare_cli_gate(&cli, &gate).is_empty(),
        "equal CLI severity accepted when emitted"
    );
    cli.diagnostics[0].severity = Some("Warning".into());
    assert!(compare_cli_gate(&cli, &gate)
        .iter()
        .any(|e| e.contains("severity")));
    let (cli, mut gate) = pair("en");
    gate.diagnostics[0].severity = Some("Warning".into());
    assert!(
        compare_cli_gate(&cli, &gate).is_empty(),
        "absent CLI severity is not compared"
    );
    let (mut cli, gate) = pair("en");
    cli.diagnostics[0].start_col = 9;
    assert!(compare_cli_gate(&cli, &gate)
        .iter()
        .any(|e| e.contains("span")));
    let (mut cli, gate) = pair("en");
    cli.diagnostics[0].code = "Other".into();
    assert!(compare_cli_gate(&cli, &gate)
        .iter()
        .any(|e| e.contains("code sequence")));
    let (mut cli, gate) = pair("ms");
    cli.diagnostics[0].message_ms = Some("zzz".into());
    assert!(compare_cli_gate(&cli, &gate)
        .iter()
        .any(|e| e.contains("message")));
}

#[test]
fn cli_wiring_proof_markers() {
    let cli = fs::read_to_string(root().join("src/cli/mod.rs")).unwrap();
    let driver = fs::read_to_string(root().join("src/driver.rs")).unwrap();
    assert!(cli_wiring_proof(&cli, &driver).is_ok());
    assert!(cli_wiring_proof(&cli.replace("validate_file(", "other_validate("), &driver).is_err());
    let suffixed = cli_wiring_proof(
        &cli.replace("validate_file(", "other_validate_file("),
        &driver,
    );
    assert!(suffixed
        .unwrap_err()
        .contains("Check arm no longer calls validate_file"));
    assert!(cli_wiring_proof(
        &cli,
        &driver.replace(".check_lowered_module(&lowered)", ".check_other(&lowered)")
    )
    .is_err());
}
