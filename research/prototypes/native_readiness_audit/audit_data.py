"""R8 native-evidence readiness audit: static data.

STATIC SOURCE AUDIT ONLY. Nothing here executes native Logicodex code, runs cargo,
invokes LLVM, or produces evidence. Anchors were read from live source at the
baseline; the validator re-checks that each cited symbol is on its cited line.
"""

SCHEMA = "logicodex.r8.native_readiness_audit/1"
BASELINE = "84409c36b0261f6b4b5de3d02a06548abd912b16"
R7_PLAN = "research/prototypes/native_evidence_plan/plan.py"

STATUSES = ("OBSERVED_SOURCE_ANCHOR", "COMMAND_CONTRACT_UNVERIFIED", "PARTIAL_HOST_EVIDENCE",
            "BLOCKED_OWNER_DECISION", "NOT_TESTED")
# Deterministic precedence used to derive each lane's single status from its fields.
STATUS_PRECEDENCE = ("BLOCKED_OWNER_DECISION", "COMMAND_CONTRACT_UNVERIFIED", "PARTIAL_HOST_EVIDENCE",
                     "OBSERVED_SOURCE_ANCHOR", "NOT_TESTED")
CONTRACT_STATUSES = ("ALL_FLAGS_OBSERVED_IN_SOURCE", "CANDIDATE_PLACEHOLDER_UNVERIFIED",
                     "NO_NATIVE_COMMAND_HOST_ONLY", "BLOCKED_OWNER_DECISION")
EVIDENCE_CLASSES = ("STATIC_SOURCE_ANCHOR", "STATIC_SOURCE_AND_TEST_ANCHOR",
                    "STATIC_SOURCE_PLUS_HOST_PROTOTYPE_REFERENCE", "HOST_PROTOTYPE_REFERENCE_ONLY",
                    "STATIC_SOURCE_AND_OWNER_BLOCKED")
LANE_IDS = tuple("NQ-%02d" % i for i in range(1, 11))
GATES = tuple("DS-%d" % i for i in range(1, 8)) + tuple("HG-%d" % i for i in range(1, 8))
CANDIDATES = ("M00", "M13", "M14", "M15")
FORBIDDEN_KEY_PARTS = ("score", "rank", "aggregate", "weight", "rating", "winner", "recommend", "overall",
                       "select", "choice", "best")
FORBIDDEN_STATUS_TOKENS = ("PASS", "FAIL", "ELIMINATED", "SELECTED", "RECOMMENDED", "EXECUTED", "VERIFIED_PASS")

# Clap CLI region of src/main.rs (struct Cli .. end of enum Commands). Flags are derived from
# `#[arg(long)]` field names (underscore -> hyphen) inside this region.
CLI_REGION = ("src/main.rs", 85, 205)

NON_CLAIMS = [
    "no native Logicodex execution was performed (native_execution_performed=false)",
    "no cargo, LLVM, or compiler invocation was made",
    "no hard-gate (DS/HG) PASS or FAIL is claimed or implied",
    "no production implementation and no production authorization (production_implementation_authorized=false)",
    "no memory-model selection, ranking, scoring, elimination or recommendation",
    "OD-RFP-1 / OD-MEM-4 remain UNRESOLVED; this audit does not resolve them",
    "F-LO-001 and F-LO-002 are observed, not fixed",
    "no Stage B closure",
    "an observed flag in source is not proof the command works; nothing was run",
]

DISPOSITION = {
    "memory_model_decided": False,
    "native_execution_performed": False,
    "open_decisions": {"OD-MEM-4": "UNRESOLVED", "OD-RFP-1": "UNRESOLVED"},
    "production_implementation_authorized": False,
    "stage_b_closed": False,
}


def A(path, line, symbol, end_line=None):
    d = {"line": line, "path": path, "symbol": symbol}
    if end_line is not None:
        d["end_line"] = end_line
    return d


M = "src/main.rs"
L = "src/layout.rs"
C = "src/codegen.rs"
SG = "src/semantic_gate.rs"
H = "src/hir.rs"
T = "src/os/target.rs"

# R7 flag claims. `scope` is "logicodex_cli" (checked against the clap region) or "external_tool"
# (cargo / python; not checkable from Logicodex source, therefore never marked verified here).
FLAG_CLAIMS = {
    "--emit-diagnostics": {"scope": "logicodex_cli", "verified": False, "anchors": [],
                           "note": "not a field of Cli/Commands in src/main.rs"},
    "--dump-hir": {"scope": "logicodex_cli", "verified": False, "anchors": [],
                   "note": "no HIR dump option in the clap region; hir.rs exposes library types only"},
    "--emit-llvm-ir": {"scope": "logicodex_cli", "verified": False, "anchors": [],
                       "note": "not a clap field; the observed IR option is `compile --emit-ir`, which is a different spelling"},
    "--freestanding": {"scope": "logicodex_cli", "verified": False, "anchors": [],
                       "note": "not a clap flag; freestanding is a value of `--target`"},
    "--emit-obj": {"scope": "logicodex_cli", "verified": False, "anchors": [],
                   "note": "not a clap field; the observed option is `compile --object-only`"},
    "--target": {"scope": "logicodex_cli", "verified": True,
                 "anchors": [A(M, 159, 'value_parser = ["native", "host", "freestanding", "wasm"]')],
                 "note": "flag exists, but its value is a target name, not an LLVM triple; R7's `<triple>` value is unverified"},
    "--manifest-path": {"scope": "external_tool", "verified": False, "anchors": [],
                        "note": "cargo flag; cargo --help was not run in this static audit"},
    "--test": {"scope": "external_tool", "verified": False, "anchors": [],
               "note": "cargo flag; the named probe test target does not exist"},
    "--host": {"scope": "external_tool", "verified": False, "anchors": [],
               "note": "argument of a not-yet-written probe script compare.py"},
    "--native": {"scope": "external_tool", "verified": False, "anchors": [],
                 "note": "argument of a not-yet-written probe script compare.py"},
}

R7_ARGV = {
    "NQ-01": ["<built-logicodex-compiler>", "--emit-diagnostics", "<probe>/case.lod"],
    "NQ-02": ["<built-logicodex-compiler>", "--dump-hir", "<probe>/case.lod"],
    "NQ-03": ["cargo", "test", "--manifest-path", "<scratch-copy>/Cargo.toml", "--test", "<probe-layout-test>"],
    "NQ-04": ["cargo", "test", "--manifest-path", "<scratch-copy>/Cargo.toml", "--test", "<probe-overflow-test>"],
    "NQ-05": ["<built-logicodex-compiler>", "--emit-llvm-ir", "<probe>/case.lod"],
    "NQ-06": ["<built-logicodex-compiler>", "--emit-llvm-ir", "--target", "<triple>", "<probe>/case.lod"],
    "NQ-07": ["<built-logicodex-compiler>", "--freestanding", "--emit-obj", "<probe>/case.lod"],
    "NQ-08": ["<built-logicodex-compiler>", "<probe>/case.lod"],
    "NQ-09": ["<built-logicodex-compiler>", "<probe>/<candidate>/case.lod"],
    "NQ-10": ["python3", "<probe>/compare.py", "--host", "<host-json>", "--native", "<native-json>"],
}

_SRC_EXT = ("R7 used `.lod`; source anchored at src/main.rs:1310 requires the `.ldx` extension, "
            "and R7 also omitted the `compile`/`check` subcommand")
EXT_ANCHOR = A(M, 1310, "fn ensure_ldx_source")
SUBCMD_ANCHORS = [A(M, 139, "enum Commands {"), A(M, 142, "Compile {"), A(M, 175, "Check {")]


def _lane(i, dim, tier, gates, src, tests, flags, contract, evidence, prereq, observed_cli, notes,
          cands=CANDIDATES, blocked=()):
    return {
        "candidates": list(cands),
        "command_contract_status": contract,
        "dimension": dim,
        "executable": False,
        "existing_test_anchors": tests,
        "flag_claims": list(flags),
        "gates": list(gates),
        "id": i,
        "missing_prerequisite": prereq,
        "non_claim": "No native execution performed; this lane records source readiness only, not a gate result.",
        "notes": notes,
        "observed_cli_surface": observed_cli,
        "observed_source_anchors": src,
        "proposed_probe_command": {"argv_template": R7_ARGV[i], "candidate_placeholder": True,
                                   "executable": False, "origin": "R7 native_evidence_plan"},
        "source_evidence_class": evidence,
        "tier": tier,
        "blocked_by": list(blocked),
    }


_GATES_FOUNDATION = {
    "NQ-01": ["DS-1", "HG-1"], "NQ-02": ["DS-1", "HG-1"], "NQ-03": ["DS-4", "HG-4"],
    "NQ-04": ["DS-4", "HG-4", "DS-6", "HG-6"], "NQ-05": ["DS-2", "HG-2"],
    "NQ-06": ["DS-2", "HG-2", "DS-4", "HG-4"], "NQ-07": ["DS-2", "HG-2"], "NQ-08": ["DS-6", "HG-6"],
    "NQ-09": ["DS-3", "HG-3", "DS-5", "HG-5", "DS-7", "HG-7"], "NQ-10": list(GATES),
}

LANES = [
    _lane("NQ-01", "semantic_gate routing", "COMMON_FOUNDATION", _GATES_FOUNDATION["NQ-01"],
          [A(SG, 24, "pub struct SemanticContext"), A(SG, 58, "pub fn check_lowered_module"),
           A(SG, 2307, "pub fn validate_lowered_module"), A(M, 816, "semantic_gate::SemanticContext {"),
           A(C, 404, "crate::semantic_gate::validate_lowered_module")],
          [A("tests/semantic_authority_boundary.rs", 2, "fn canonical_semantic_authority_is_explicit"),
           A("tests/diagnostics_fail_fast.rs", 49, "fn compile_fail")],
          ["--emit-diagnostics"], "CANDIDATE_PLACEHOLDER_UNVERIFIED", "STATIC_SOURCE_AND_TEST_ANCHOR",
          "A diagnostics-emitting CLI option confirmed in source, a built compiler artifact, and owner authorization for native probes.",
          {"argv": ["logicodex", "check", "<FILE.ldx>"], "anchors": [A(M, 175, "Check {"), EXT_ANCHOR],
           "adopted": False},
          "Gate routing is anchored in source (SemanticContext, validate_lowered_module called at the codegen boundary, "
          "src/codegen.rs:404). " + _SRC_EXT + ".",
          blocked=["BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"]),
    _lane("NQ-02", "HIR canonical representation", "COMMON_FOUNDATION", _GATES_FOUNDATION["NQ-02"],
          [A(H, 309, "pub struct HirModule"), A(H, 346, "pub struct LoweredModule"),
           A(H, 828, "pub struct LoweringContext"), A(M, 725, "fn compile_v130_pipeline(")],
          [A("tests/e2e_pipeline.rs", 32, "fn check(")],
          ["--dump-hir"], "CANDIDATE_PLACEHOLDER_UNVERIFIED", "STATIC_SOURCE_AND_TEST_ANCHOR",
          "No HIR dump interface exists in the CLI; one would need owner-authorized production change or an in-process library harness.",
          None,
          "HIR types are real and public in the library, but no CLI option exposes them; `--dump-hir` is a candidate placeholder only.",
          blocked=["BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"]),
    _lane("NQ-03", "LayoutEngine target propagation", "COMMON_FOUNDATION", _GATES_FOUNDATION["NQ-03"],
          [A(L, 47, "pub struct TargetLayout"), A(L, 74, "pub fn with_pointer_size"),
           A(L, 85, "pub fn new(types: &'a crate::types::TypeRegistry, _target: &TargetLayout)", 90),
           A(L, 88, "target: TargetLayout::native(),"), A(M, 1148, "layout::LayoutEngine {"),
           A("src/ffi/raylib.rs", 46, "LayoutEngine::new(registry, &target)")],
          [A(L, 269, "fn computes_natural_struct_layout"), A(L, 304, "fn computes_packed_struct_layout")],
          ["--manifest-path", "--test"], "CANDIDATE_PLACEHOLDER_UNVERIFIED", "STATIC_SOURCE_AND_TEST_ANCHOR",
          "A probe test target (<probe-layout-test>) does not exist; scratch-copy build and owner authorization required.",
          None,
          "F-LO-001 confirmed at src/layout.rs:85-90: `new` takes `_target` but stores TargetLayout::native(). "
          "Existing layout tests build the struct literal directly (src/layout.rs:272) and so do not exercise `new`. "
          "Observed, not fixed.",
          blocked=["BLK-F-LO-001", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"]),
    _lane("NQ-04", "LayoutEngine checked arithmetic", "COMMON_FOUNDATION", _GATES_FOUNDATION["NQ-04"],
          [A(L, 150, "element_size.saturating_mul(*len)"), A(L, 198, "fn align_to"),
           A(L, 206, "value + alignment - remainder"), A(C, 2137, "_ => Ok(self.i64_type.into())")],
          [A(L, 338, "fn rejects_unknown_field_type")],
          ["--manifest-path", "--test"], "CANDIDATE_PLACEHOLDER_UNVERIFIED", "STATIC_SOURCE_AND_TEST_ANCHOR",
          "A probe test target (<probe-overflow-test>) does not exist; OD-RFP-1 owns the registered failure identity.",
          None,
          "F-LO-002 confirmed: saturating_mul at src/layout.rs:150 and unchecked addition at src/layout.rs:206. "
          "No existing test was observed that exercises either overflow path. Observed, not fixed.",
          blocked=["BLK-OD-RFP-1", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"]),
    _lane("NQ-05", "LLVM lowering", "COMMON_FOUNDATION", _GATES_FOUNDATION["NQ-05"],
          [A(C, 396, "pub fn compile_v130_lowered"), A(C, 516, ".print_to_file(&ir_path)"),
           A(C, 2117, "fn hir_type_to_llvm"), A(M, 150, "emit_ir: bool,")],
          [A("tests/e2e_pipeline.rs", 49, '.arg("--emit-ir")'),
           A("tests/llvm23_codegen_api.rs", 18, "fn scalable_vector_fn_type_fails_closed"),
           A("tests/p1b3_array_codegen_barrier.rs", 35, "fn run_compile_emit_ir")],
          ["--emit-llvm-ir"], "CANDIDATE_PLACEHOLDER_UNVERIFIED", "STATIC_SOURCE_AND_TEST_ANCHOR",
          "R7 spelling `--emit-llvm-ir` is not in source; a built compiler artifact and owner authorization are required.",
          {"argv": ["logicodex", "compile", "--emit-ir", "<FILE.ldx>"],
           "anchors": [A(M, 142, "Compile {"), A(M, 150, "emit_ir: bool,"), EXT_ANCHOR], "adopted": False},
          "An IR emit option exists under a different spelling (`--emit-ir`) and is used by existing tests. "
          "It is recorded as observed surface only; R7's flag remains unverified.",
          blocked=["BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH", "BLK-OD-FIRST-SLICE"]),
    _lane("NQ-06", "ABI", "COMMON_FOUNDATION", _GATES_FOUNDATION["NQ-06"],
          [A("src/codegen_contract.rs", 23, "pub trait CodegenBackend"), A("src/ffi.rs", 33, "pub enum CallingConvention"),
           A(T, 77, "pub enum CompilationTarget"), A(T, 88, "pub fn parse"),
           A(M, 159, 'value_parser = ["native", "host", "freestanding", "wasm"]')],
          [A("tests/llvm23_target_contract.rs", 125, "fn llvm23_x86_64_data_layout_contract_is_frozen"),
           A("tests/llvm23_target_contract.rs", 147, "fn llvm23_wasm_data_layout_contract_is_frozen")],
          ["--emit-llvm-ir", "--target"], "CANDIDATE_PLACEHOLDER_UNVERIFIED", "STATIC_SOURCE_AND_TEST_ANCHOR",
          "`--target` takes a target name, not a triple; no triple-selection option was observed. Depends on NQ-03 / F-LO-001.",
          {"argv": ["logicodex", "compile", "--target", "<native|host|freestanding|wasm>", "<FILE.ldx>"],
           "anchors": [A(M, 159, 'value_parser = ["native", "host", "freestanding", "wasm"]')], "adopted": False},
          "CompilationTarget::parse accepts `freestanding-<arch>` (src/os/target.rs:88) but the clap value_parser at "
          "src/main.rs:159 does not list it; this apparent mismatch is recorded, not resolved.",
          blocked=["BLK-F-LO-001", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"]),
    _lane("NQ-07", "freestanding zero-runtime behavior", "COMMON_FOUNDATION", _GATES_FOUNDATION["NQ-07"],
          [A(T, 128, "pub fn is_freestanding"), A(C, 481, "OutputKind::FreestandingObject"),
           A(M, 152, "object_only: bool,"), A("src/runtime/runtime_actor.c", 116, "logicodex_spawn(entry)")],
          [A("tests/freestanding_v144_gaps.rs", 87, "fn g2_panic_handler_exists")],
          ["--freestanding", "--emit-obj"], "CANDIDATE_PLACEHOLDER_UNVERIFIED", "STATIC_SOURCE_AND_TEST_ANCHOR",
          "Neither R7 flag exists; freestanding is a `--target` value. Existing freestanding tests are string-presence checks of a spec, not zero-runtime proof.",
          {"argv": ["logicodex", "compile", "--target", "freestanding", "--object-only", "<FILE.ldx>"],
           "anchors": [A(M, 152, "object_only: bool,"), A(M, 159, 'value_parser = ["native", "host", "freestanding", "wasm"]')],
           "adopted": False},
          "Observed alternative spellings are recorded as surface only. The test header states src/os/* tests assert the spec contract exists.",
          blocked=["BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH", "BLK-OD-FIRST-SLICE"]),
    _lane("NQ-08", "deterministic checked failure", "COMMON_FOUNDATION", _GATES_FOUNDATION["NQ-08"],
          [A(SG, 2307, "pub fn validate_lowered_module"), A(L, 212, "fn layout_error")],
          [A("tests/diagnostics_fail_fast.rs", 49, "fn compile_fail")],
          [], "BLOCKED_OWNER_DECISION", "STATIC_SOURCE_AND_OWNER_BLOCKED",
          "OD-RFP-1 (= OD-MEM-4) owner decision and registered failure identities.",
          None,
          "Existing diagnostics exist, but registered runtime failure identity for the memory model is owner-blocked.",
          blocked=["BLK-OD-RFP-1", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"]),
    _lane("NQ-09", "ownership, value independence, aliasing, lifetime, safety", "CANDIDATE_NATIVE",
          _GATES_FOUNDATION["NQ-09"],
          [], [],
          [], "NO_NATIVE_COMMAND_HOST_ONLY", "HOST_PROTOTYPE_REFERENCE_ONLY",
          "No native candidate implementation exists; first-slice scope is owner-controlled (OD-MEM-5) and OD-RFP-1 is unresolved.",
          None,
          "No src/ anchor exists for candidates M00/M13/M14/M15: they are host prototypes only "
          "(research/prototypes/falsification_m13_m14_m15, research/prototypes/common_controls).",
          blocked=["BLK-OD-FIRST-SLICE", "BLK-OD-RFP-1", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"]),
    _lane("NQ-10", "host-vs-native parity", "CANDIDATE_NATIVE", _GATES_FOUNDATION["NQ-10"],
          [A(M, 725, "fn compile_v130_pipeline(")], [],
          ["--host", "--native"], "NO_NATIVE_COMMAND_HOST_ONLY", "STATIC_SOURCE_PLUS_HOST_PROTOTYPE_REFERENCE",
          "compare.py does not exist; native JSON output does not exist; depends on NQ-01..NQ-09.",
          None,
          "Host runners exist (research/prototypes/common_controls/runner.py and others); the comparison script is a placeholder.",
          blocked=["BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH", "BLK-OD-FIRST-SLICE"]),
]

# Host-prototype reference paths (existence-checked; not anchors into Logicodex source).
HOST_REFERENCES = {
    "NQ-09": ["research/prototypes/falsification_m13_m14_m15/falsify_runner.py",
              "research/prototypes/common_controls/common_corpus.py"],
    "NQ-10": ["research/prototypes/common_controls/runner.py",
              "research/prototypes/falsification_m13_m14_m15/falsify_runner.py",
              "research/prototypes/comparative_ledger/runner.py"],
}

FOUNDATION_FINDINGS = [
    {"id": "F-LO-001", "title": "LayoutEngine::new ignores the supplied target", "status": "OBSERVED_NOT_FIXED",
     "doc_ref": A("docs/architecture/stage-b-memory-common-foundation-audit.md", 9, "## F-LO-001"),
     "anchors": [A(L, 85, "pub fn new(types: &'a crate::types::TypeRegistry, _target: &TargetLayout)", 90),
                 A(L, 88, "target: TargetLayout::native(),"),
                 A("src/ffi/raylib.rs", 46, "LayoutEngine::new(registry, &target)"),
                 A(M, 1148, "layout::LayoutEngine {")],
     "related_observation": "src/main.rs:1148 builds LayoutEngine by struct literal with TargetLayout::default(), bypassing `new`; "
                            "src/ffi/raylib.rs:46 calls `new` with TargetLayout::native(), so the ignored parameter is not observable there.",
     "lanes": ["NQ-03", "NQ-06"], "gates": ["DS-4", "HG-4"]},
    {"id": "F-LO-002", "title": "Layout arithmetic has overflow-risk paths", "status": "OBSERVED_NOT_FIXED",
     "doc_ref": A("docs/architecture/stage-b-memory-common-foundation-audit.md", 18, "## F-LO-002"),
     "anchors": [A(L, 150, "element_size.saturating_mul(*len)"), A(L, 206, "value + alignment - remainder")],
     "related_observation": "array size saturates instead of failing; align_to adds padding without a checked operation.",
     "lanes": ["NQ-04"], "gates": ["DS-4", "HG-4", "DS-6", "HG-6"]},
    {"id": "RELATED-INT-WIDTH", "title": "Codegen collapses all integer widths to i64", "status": "OBSERVED_NOT_FIXED",
     "doc_ref": None,
     "anchors": [A(C, 2136, "All integer widths (I8..U64) collapse to i64"), A(C, 2137, "_ => Ok(self.i64_type.into())")],
     "related_observation": "layout.rs distinguishes integer widths while codegen uses a uniform i64 model; relevant to ABI/layout parity.",
     "lanes": ["NQ-05", "NQ-06"], "gates": ["DS-2", "HG-2", "DS-4", "HG-4"]},
]
