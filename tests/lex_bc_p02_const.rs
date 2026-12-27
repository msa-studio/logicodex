//! LEX-BC Stage 1 P0-2 `const` / `TETAP`, root-constant phase.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::path::PathBuf;
use std::process::{Command, Output};

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_p02_const_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp project");
    for (file, source) in files {
        std::fs::write(dir.join(file), source).expect("write source");
    }
    dir.join("main.ldx")
}

fn compiler(command: &str, root: &PathBuf) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg(command)
        .arg(root)
        .args(["--lang", "en"])
        .output()
        .expect("spawn compiler")
}

/// (exit code, stdout) of the compiled program.
fn run(source: &str, name: &str) -> (Option<i32>, String) {
    let root = project(name, &[("main.ldx", source)]);
    let built = compiler("compile", &root);
    assert!(
        built.status.success(),
        "{name}: {source}\n{}",
        ldx::categories(&String::from_utf8_lossy(&built.stderr))
    );
    let ran = Command::new(root.with_extension(""))
        .output()
        .expect("spawn executable");
    (
        ran.status.code(),
        String::from_utf8_lossy(&ran.stdout).into_owned(),
    )
}

fn same_as_literal(name: &str, with_const: &str, with_literal: &str) {
    let expected = run(with_literal, &format!("{name}_literal"));
    assert_eq!(run(with_const, name), expected, "{with_const}");
}

fn stderr_of(files: &[(&str, &str)], name: &str) -> String {
    let output = compiler("check", &project(name, files));
    let stderr = ldx::categories(&String::from_utf8_lossy(&output.stderr));
    assert!(!output.status.success(), "{name} was accepted: {files:?}");
    for crash in ["Internal compiler error", "panicked"] {
        assert!(!stderr.contains(crash), "{name}: {stderr}");
    }
    stderr
}

/// The English catalog text of `key`, up to its first parameter.
fn text_of(key: &str) -> String {
    let catalog: serde_json::Value =
        serde_json::from_str(include_str!("../dict/messages.json")).expect("catalog");
    fn find<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a str> {
        let object = value.as_object()?;
        match object.get(key) {
            Some(entry) => entry["en"].as_str(),
            None => object.values().find_map(|child| find(child, key)),
        }
    }
    let text = find(&catalog, key).unwrap_or_else(|| panic!("unknown key {key}"));
    text.split(['{', '`']).next().unwrap().to_string()
}

fn rejected(source: &str, name: &str, key: &str, line: usize) {
    let stderr = stderr_of(&[("main.ldx", source)], name);
    assert!(stderr.contains(&text_of(key)), "{name} {key}: {stderr}");
    assert!(
        stderr.contains(&format!("span: main.ldx:{line}:")),
        "{name} line {line}: {stderr}"
    );
}

#[test]
fn arithmetic_tetap_forward_references_and_i64_minimum() {
    same_as_literal(
        "english",
        "const ANSWER: I64 = 6 * 7;\nPAPAR ANSWER;\n",
        "PAPAR 42;\n",
    );
    same_as_literal(
        "malay",
        "TETAP JAWAPAN: I64 = 6 * 7;\nlet tetap: I64 = JAWAPAN / 7;\nPAPAR tetap;\n",
        "PAPAR 6;\n",
    );
    same_as_literal(
        "forward",
        "const K1: I64 = N + 1;\nconst N: I64 = -(SIX * 7) + 84 / 2;\nconst SIX: I64 = 6;\nPAPAR K1;\n",
        "PAPAR 1;\n",
    );
    same_as_literal(
        "minimum",
        "const MINIMUM: I64 = -9223372036854775808;\nPAPAR MINIMUM;\nPAPAR -9223372036854775808;\n",
        "let m: I64 = -9223372036854775807 - 1;\nPAPAR m;\nPAPAR m;\n",
    );
}

#[test]
fn constants_behave_like_literals_in_every_position() {
    let program = |n: &str, m: &str| {
        format!(
            "function id<T>(x: T) -> T begin return x; end\n\
             function inner<T>(x: T) -> I64 begin return {n}; end\n\
             function main() -> I64 begin\n\
             let a: [I64; 4] = [1, 2, 3, 4];\n\
             let b: [I64; 2] = [{n}, 8];\n\
             let o: Option<I64> = Some({n});\n\
             let s: I8 = {m};\n\
             let i: I64 = 0;\n\
             a[{n}] = {n};\n\
             while i < {n} begin i = i + 1; end\n\
             if i == {n} begin PAPAR a[{n}]; end else begin PAPAR {n}; end\n\
             match o begin Some(v) => begin PAPAR v + {n}; end, None => begin PAPAR {n}; end end\n\
             match {n} begin 2 => begin PAPAR b[0]; end, _ => begin PAPAR {n}; end end\n\
             PAPAR id({n});\n\
             PAPAR inner(true);\n\
             PAPAR s;\n\
             PAPAR -{n};\n\
             PAPAR {n} as I32;\n\
             return b[1] + {n};\n\
             end\n"
        )
    };
    let constants = "const N: I64 = 2;\nconst M: I8 = 3;\n";
    same_as_literal(
        "positions",
        &format!("{constants}{}", program("N", "M")),
        &program("2", "3"),
    );
}

#[test]
fn locals_and_parameters_shadow_constants() {
    same_as_literal(
        "shadow",
        "const N: I64 = 2;\nfunction f(N: I64) -> I64 begin return N; end\n\
         function main() -> I64 begin let N: I64 = 9; PAPAR N; PAPAR f(7); return 0; end\n",
        "function f(x: I64) -> I64 begin return x; end\n\
         function main() -> I64 begin PAPAR 9; PAPAR f(7); return 0; end\n",
    );
}

#[test]
fn invalid_constants_are_rejected_with_key_and_position() {
    let cycle = "semantic_gate.constant_cycle";
    let invalid = "semantic_gate.constant_expression_invalid";
    let range = "semantic_gate.literal_out_of_range";
    let zero = "semantic_gate.division_by_zero";
    for (name, source, key, line) in [
        (
            "cycle",
            "const A: I64 = B + 1;\nconst B: I64 = A + 1;\nPAPAR A;\n",
            cycle,
            1,
        ),
        ("range", "const TOO_BIG: I8 = 128;\n", range, 1),
        (
            "overflow",
            "const BAD: I64 = 9223372036854775807 + 1;\n",
            "semantic_gate.constant_overflow",
            1,
        ),
        (
            "intermediate_overflow",
            "const BAD: I64 = 9223372036854775807 + 1 - 1;\n",
            "semantic_gate.constant_overflow",
            1,
        ),
        (
            "u8_intermediate_overflow",
            "const BAD: U8 = 200 + 100 - 100;\n",
            "semantic_gate.constant_overflow",
            1,
        ),
        ("divide", "const BAD: I64 = 1 / 0;\n", zero, 1),
        ("modulo", "const BAD: I64 = 1 % 0;\n", zero, 1),
        ("bool_type", "const B: Bool = 4;\n", invalid, 1),
        ("bool_value", "const B: I64 = true;\n", invalid, 1),
        ("text", "const S: I64 = \"x\";\n", invalid, 1),
        (
            "compare",
            "const A: I64 = 1;\nconst B: I64 = A > 2;\n",
            invalid,
            2,
        ),
        ("shift", "const S: I64 = 1 << 3;\n", invalid, 1),
        (
            "call",
            "function v() -> I64 begin return 1; end\nconst BAD: I64 = v();\n",
            invalid,
            2,
        ),
        (
            "narrowing",
            "const W: I64 = 1;\nconst N: I8 = W;\n",
            invalid,
            2,
        ),
        (
            "typed_use",
            "const W: I64 = 1;\nlet n: I8 = W;\n",
            "semantic_gate.implicit_integer_conversion",
            2,
        ),
        (
            "assignment",
            "const A: I64 = 42;\nA = 7;\n",
            "semantic_gate.assignment_target_not_writable",
            2,
        ),
        (
            "in_function",
            "function f() -> I64 begin\nconst N: I64 = 1;\nreturn 0;\nend\n",
            "hir.construct_not_supported_in_block",
            2,
        ),
        (
            "in_if",
            "if true begin\nconst N: I64 = 1;\nend\n",
            "hir.construct_not_supported_in_block",
            2,
        ),
    ] {
        rejected(source, name, key, line);
    }
}

#[test]
fn zero_divisor_and_index_errors_match_the_literal_ones() {
    let zero = |z: &str| format!("const Z: I64 = 0;\nlet a: I64 = 4;\nPAPAR a / {z};\n");
    let index = |i: &str| format!("const I: I64 = 5;\nlet a: [I64; 2] = [1, 2];\nPAPAR a[{i}];\n");
    for (name, with_const, with_literal) in [
        ("zero", zero("Z"), zero("0")),
        ("index", index("I"), index("5")),
    ] {
        let expected = stderr_of(&[("main.ldx", &with_literal)], &format!("{name}_lit"));
        let actual = stderr_of(&[("main.ldx", &with_const)], name);
        let strip = |text: &str| {
            text.lines()
                .filter(|line| !line.starts_with("span:"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert_eq!(strip(&actual), strip(&expected));
    }
}

#[test]
fn diagnostics_follow_source_order_every_time() {
    let source = "const A: I8 = 200;\nconst B: I64 = 1 / 0;\nconst D: I64 = 1 << 1;\n";
    let first = stderr_of(&[("main.ldx", source)], "order");
    let positions: Vec<_> = [1, 2, 3]
        .iter()
        .map(|line| {
            first
                .find(&format!("span: main.ldx:{line}:"))
                .expect(&first)
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{first}"
    );
    for _ in 0..8 {
        assert_eq!(stderr_of(&[("main.ldx", source)], "order"), first);
    }
}

#[test]
fn array_length_constants_match_literal_lengths() {
    let source = "const N: I64 = 2;\nfunction main() -> I64 begin\n    let a: [I64; N] = [1, 2];\n    return array_len(a);\nend\n";
    let literal = "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    return array_len(a);\nend\n";
    same_as_literal("array_length", source, literal);
}

#[test]
fn qualified_array_length_constants_work_after_import() {
    let source = "import geo;\nfunction main() -> I64 begin\n    let a: [I64; geo.N] = [1, 2, 3];\n    return array_len(a);\nend\n";
    let root = project(
        "qualified_array_length",
        &[
            ("main.ldx", source),
            ("geo.ldx", "public const N: I64 = 3;\n"),
        ],
    );
    let built = compiler("compile", &root);
    assert!(
        built.status.success(),
        "{}",
        ldx::categories(&String::from_utf8_lossy(&built.stderr))
    );
    let ran = Command::new(root.with_extension(""))
        .output()
        .expect("run executable");
    assert_eq!(ran.status.code(), Some(3));
}

#[test]
fn qualified_array_lengths_keep_same_named_constants_separate() {
    let source = "import geo;\nimport math;\nfunction main() -> I64 begin\n    let a: [I64; geo.N] = [1, 2];\n    let b: [I64; math.N] = [3, 4, 5];\n    return array_len(a) + array_len(b);\nend\n";
    let root = project(
        "qualified_array_length_same_names",
        &[
            ("main.ldx", source),
            ("geo.ldx", "public const N: I64 = 2;\n"),
            ("math.ldx", "public const N: I64 = 3;\n"),
        ],
    );
    let built = compiler("compile", &root);
    assert!(
        built.status.success(),
        "{}",
        ldx::categories(&String::from_utf8_lossy(&built.stderr))
    );
    let ran = Command::new(root.with_extension(""))
        .output()
        .expect("run executable");
    assert_eq!(ran.status.code(), Some(5));
}

#[test]
fn invalid_named_array_length_reports_once_at_the_use() {
    let stderr = stderr_of(
        &[("main.ldx", "const N: I64 = -1;\nlet a: [I64; N] = [1];\n")],
        "invalid_array_length",
    );
    assert_eq!(
        stderr.matches(&text_of("hir.array_length_invalid")).count(),
        1,
        "{stderr}"
    );
    assert!(stderr.contains("span: main.ldx:2:"), "{stderr}");
}

#[test]
fn unsigned_i64_minimum_magnitude_needs_a_unary_minus() {
    for (name, source) in [
        ("bare", "PAPAR 9223372036854775808;\n"),
        (
            "binary",
            "let a: I64 = 1;\nPAPAR a - 9223372036854775808;\n",
        ),
        ("length", "let a: [I64; 9223372036854775808] = [1];\n"),
        ("grouped", "PAPAR -(9223372036854775808);\n"),
    ] {
        let stderr = stderr_of(&[("main.ldx", source)], name);
        assert!(stderr.contains("does not fit in i64"), "{name}: {stderr}");
    }
}

#[test]
fn const_is_a_reserved_word_and_names_do_not_collide() {
    for (name, source) in [
        ("reserved", "const const: I64 = 1;\n"),
        ("as_name", "let const: I64 = 1;\n"),
        ("duplicate", "const N: I64 = 1;\nconst N: I64 = 2;\n"),
        (
            "callable",
            "function N() -> I64 begin return 1; end\nconst N: I64 = 1;\n",
        ),
        (
            "type",
            "struct N begin value: I64; end\nconst N: I64 = 1;\n",
        ),
    ] {
        stderr_of(&[("main.ldx", source)], name);
    }
}

#[test]
fn non_integer_constants_accept_same_typed_literals_and_references_only() {
    let source = "const B: Bool = true;\nconst B2: Bool = B;\nconst F: F64 = 1.5;\nconst F2: F64 = F;\nconst S: STR[4] = \"ok\";\nconst S2: STR[4] = S;\n";
    let output = compiler("check", &project("non_integer", &[("main.ldx", source)]));
    assert!(
        output.status.success(),
        "{}",
        ldx::categories(&String::from_utf8_lossy(&output.stderr))
    );
    for (name, bad) in [
        (
            "bool_arithmetic",
            "const B: Bool = true;\nconst X: Bool = B + true;\n",
        ),
        (
            "float_arithmetic",
            "const F: F64 = 1.5;\nconst X: F64 = F + 1.0;\n",
        ),
        (
            "text_arithmetic",
            "const S: STR[4] = \"ok\";\nconst X: STR[4] = S + S;\n",
        ),
    ] {
        rejected(bad, name, "semantic_gate.constant_expression_invalid", 2);
    }
}

#[test]
fn imported_constants_are_rejected_and_never_resolve_to_a_root_constant() {
    let root = "import geo;\nconst N: I64 = 1;\nPAPAR geo.N;\n";
    // A module without that name, and a module body naming a root constant.
    let empty = "public function f() -> I64 begin return 0; end\n";
    stderr_of(&[("main.ldx", root), ("geo.ldx", empty)], "absent");
    for (name, main, module) in [
        (
            "leak",
            "import geo;\nconst N: I64 = 1;\nPAPAR geo.f();\n",
            "public function f() -> I64 begin return N; end\n",
        ),
        (
            "generic_leak",
            "import geo;\nconst N: I64 = 1;\nPAPAR geo.f(2);\n",
            "public function f<T>(x: T) -> I64 begin return N; end\n",
        ),
    ] {
        let stderr = stderr_of(&[("main.ldx", main), ("geo.ldx", module)], name);
        assert!(
            stderr.contains(&text_of("hir.name_not_found")),
            "{name}: {stderr}"
        );
    }
}

#[test]
fn constant_cycle_through_imported_module_reports_the_module_name() {
    let stderr = stderr_of(
        &[
            ("main.ldx", "import geo;\nPAPAR geo.f();\n"),
            (
                "geo.ldx",
                "const A: I64 = B + 1;\nconst B: I64 = A + 1;\npublic function f() -> I64 begin\n    return A;\nend\n",
            ),
        ],
        "module_cycle",
    );
    assert!(
        stderr.contains(&text_of("semantic_gate.constant_cycle")),
        "{stderr}"
    );
}

#[test]
fn qualified_constant_error_names_the_imported_module() {
    let stderr = stderr_of(
        &[
            ("main.ldx", "import geo;\nPAPAR geo.N;\n"),
            ("geo.ldx", "const N: I64 = 4;\n"),
        ],
        "module_error",
    );
    assert!(stderr.contains("geo"), "{stderr}");
}

#[test]
fn deep_dependency_chains_do_not_exhaust_the_stack() {
    const LINKS: usize = 20_000;
    let mut source: String = (0..LINKS)
        .map(|i| format!("const C{i}: I64 = C{} + 1;\n", i + 1))
        .collect();
    source.push_str(&format!("const C{LINKS}: I64 = 0;\nPAPAR C0;\n"));
    let output = compiler("check", &project("deep", &[("main.ldx", &source)]));
    assert!(
        output.status.success(),
        "{:?}\n{}",
        output.status,
        ldx::categories(&String::from_utf8_lossy(&output.stderr))
    );
}

#[test]
fn dependency_errors_are_reported_in_declaration_order_once() {
    let stderr = stderr_of(
        &[(
            "main.ldx",
            "const A: I8 = B + 200;\nconst B: I64 = 1 / 0;\nconst D: I8 = 300;\n",
        )],
        "dependency_order",
    );
    let line = |n: usize| stderr.find(&format!("span: main.ldx:{n}:")).expect(&stderr);
    assert!(line(2) < line(3), "{stderr}");
    let stderr = stderr_of(
        &[(
            "main.ldx",
            "const A: I8 = 100 + B * 100;\nconst B: I64 = 2;\nconst X: I64 = Y;\nconst Y: I64 = 1 / 0;\nconst Z: I8 = 300;\n",
        )],
        "dependency_order_later",
    );
    let positions: Vec<_> = [1, 4, 5]
        .iter()
        .map(|n| stderr.find(&format!("span: main.ldx:{n}:")).expect(&stderr))
        .collect();
    assert!(positions.windows(2).all(|p| p[0] < p[1]), "{stderr}");
    let stderr = stderr_of(&[("main.ldx", "const A: I64 = A + A;\n")], "self_cycle");
    let cycle = text_of("semantic_gate.constant_cycle");
    assert_eq!(stderr.matches(&cycle).count(), 1, "{stderr}");
}

#[test]
fn constants_may_not_use_the_reserved_prefix() {
    for (name, source) in [
        ("prefix", "const __ldx_x: I64 = 1;\n"),
        (
            "prefix_with_test",
            "const __ldx_x: I64 = 1;\ntest function t() -> I64 begin return 0; end\n",
        ),
    ] {
        rejected(source, name, "hir.reserved_prefix", 1);
    }
}

#[test]
fn card3_unknown_array_lengths_report_one_name_error_in_each_module() {
    let root_cases = [
        (
            "unknown_fn_param_length",
            "function f(n: I64, a: [I64; n]) -> I64 begin return 1; end\n",
        ),
        (
            "unknown_struct_length",
            "struct B begin v: [I64; NOPE]; end\nfunction main() -> I64 begin return 1; end\n",
        ),
    ];
    for (name, source) in root_cases {
        let stderr = stderr_of(&[("main.ldx", source)], name);
        assert!(stderr.contains("Name '"), "{name}: {stderr}");
        assert!(stderr.contains("was not found"), "{name}: {stderr}");
    }
    let root = project(
        "unknown_qualified_length",
        &[
            (
                "main.ldx",
                "function main() -> I64 begin let a: [I64; geo.N] = [1]; return 1; end\n",
            ),
            ("geo.ldx", "public const N: I64 = 1;\n"),
        ],
    );
    let output = compiler("check", &root);
    let stderr = ldx::categories(&String::from_utf8_lossy(&output.stderr));
    assert!(
        !output.status.success(),
        "unknown_qualified_length was accepted"
    );
    assert!(stderr.contains("Name '"), "{stderr}");
    assert!(stderr.contains("was not found"), "{stderr}");
    let stderr = stderr_of(
        &[
            (
                "main.ldx",
                "import bad;\nfunction main() -> I64 begin return 1; end\n",
            ),
            (
                "bad.ldx",
                "function f(a: [I64; NOPE]) -> I64 begin return 1; end\n",
            ),
        ],
        "unknown_imported_length",
    );
    assert!(stderr.contains("Name '"), "{stderr}");
    assert!(stderr.contains("was not found"), "{stderr}");
}

#[test]
fn card3_cross_module_constant_expression_is_a_length() {
    let root = project(
        "cross_module_constant_expression",
        &[
            (
                "main.ldx",
                "import alt;\nfunction main() -> I64 begin\n    let a: [I64; alt.M] = [1, 2, 3, 4];\n    return array_len(a);\nend\n",
            ),
            ("alt.ldx", "import geo;\npublic const M: I64 = geo.N + 1;\n"),
            ("geo.ldx", "public const N: I64 = 3;\n"),
        ],
    );
    let built = compiler("compile", &root);
    assert!(
        built.status.success(),
        "{}",
        ldx::categories(&String::from_utf8_lossy(&built.stderr))
    );
    let ran = Command::new(root.with_extension(""))
        .output()
        .expect("run executable");
    assert_eq!(ran.status.code(), Some(4));
}

#[test]
fn card3_array_length_message_carries_the_written_value_and_code() {
    let stderr = stderr_of(
        &[(
            "main.ldx",
            "const N: Bool = true;\nfunction main() -> I64 begin\n    let a: [I64; N] = [1];\n    return 1;\nend\n",
        )],
        "array_length_bool",
    );
    assert!(stderr.contains("code: LDX-0129"), "{stderr}");
    assert!(
        stderr.contains("Array length `N = true` must be an integer"),
        "{stderr}"
    );
}

#[test]
fn card3_generic_array_named_forms_lower() {
    let root = project(
        "generic_array_named",
        &[(
            "main.ldx",
            "const N: I64 = 2;\nfunction s<T>(a: [T; N], x: T) -> T begin return x; end\nfunction main() -> I64 begin\n    let a: [I64; N] = [1, 2];\n    let o = Some(a[1]);\n    return a[1];\nend\n",
        )],
    );
    let checked = compiler("check", &root);
    assert!(
        checked.status.success(),
        "{}",
        ldx::categories(&String::from_utf8_lossy(&checked.stderr))
    );
}

#[test]
fn constant_of_an_enum_type_still_compiles() {
    let source = "enum Colour begin Red; Blue; end\nconst SHADE: Colour = Colour::Blue;\nconst N: I64 = 2;\nfunction main() -> I64 begin\n    let a: [I64; N] = [1, 2];\n    return array_len(a);\nend\n";
    let root = project("enum_constant", &[("main.ldx", source)]);
    let built = compiler("compile", &root);
    assert!(
        built.status.success(),
        "{}",
        ldx::categories(&String::from_utf8_lossy(&built.stderr))
    );
    let ran = Command::new(root.with_extension(""))
        .output()
        .expect("run executable");
    assert_eq!(ran.status.code(), Some(2));
}

#[test]
fn imported_module_enum_constant_still_compiles() {
    let root = project(
        "imported_enum_constant",
        &[
            (
                "main.ldx",
                "import geo;\nfunction main() -> I64 begin\n    let a: [I64; geo.N] = [1, 2];\n    return array_len(a);\nend\n",
            ),
            (
                "geo.ldx",
                "public enum E begin A; B; end\npublic const X: E = E::A;\npublic const N: I64 = 2;\n",
            ),
        ],
    );
    let built = compiler("compile", &root);
    assert!(
        built.status.success(),
        "{}",
        ldx::categories(&String::from_utf8_lossy(&built.stderr))
    );
    let ran = Command::new(root.with_extension(""))
        .output()
        .expect("run executable");
    assert_eq!(ran.status.code(), Some(2));
}

#[test]
fn a_failed_length_constant_reports_why_it_failed_once() {
    for (name, source, key) in [
        (
            "length_cycle",
            "const A: I64 = B;\nconst B: I64 = A;\nfn f(a: [I64; A]) -> I64 begin return 1; end\nPAPAR 1;\n",
            "semantic_gate.constant_cycle",
        ),
        (
            "length_overflow",
            "const A: I64 = 9223372036854775807 + 1;\nfn f(a: [I64; A]) -> I64 begin return 1; end\nPAPAR 1;\n",
            "semantic_gate.constant_overflow",
        ),
        (
            "length_division",
            "const A: I64 = 1 / 0;\nfn f(a: [I64; A]) -> I64 begin return 1; end\nPAPAR 1;\n",
            "semantic_gate.division_by_zero",
        ),
    ] {
        let stderr = stderr_of(&[("main.ldx", source)], name);
        assert_eq!(stderr.matches(&text_of(key)).count(), 1, "{name}: {stderr}");
        assert!(!stderr.contains("was not found"), "{name}: {stderr}");
        assert!(stderr.contains("span: main.ldx:1:"), "{name}: {stderr}");
    }
}

#[test]
fn an_oversized_literal_length_is_reported_once_with_a_position() {
    let stderr = stderr_of(
        &[(
            "main.ldx",
            "fn f(a: [I64; 4294967296]) -> I64 begin return 7; end\nPAPAR 1;\n",
        )],
        "oversized_literal_length",
    );
    assert_eq!(stderr.matches("code: LDX-0129").count(), 1, "{stderr}");
    assert!(stderr.contains("span: main.ldx:1:"), "{stderr}");
}

#[test]
fn card3_array_length_message_keeps_named_source_for_range_and_float() {
    let cases = [
        (
            "negative_named_length",
            "const N: I64 = -5;\nfunction main() -> I64 begin\n    let a: [I64; N] = [1];\n    return 1;\nend\n",
            "N = -5",
        ),
        (
            "float_named_length",
            "const N: F64 = 1.5;\nfunction main() -> I64 begin\n    let a: [I64; N] = [1];\n    return 1;\nend\n",
            "N = 1.5",
        ),
    ];
    for (name, source, expected) in cases {
        let stderr = stderr_of(&[("main.ldx", source)], name);
        assert!(stderr.contains(expected), "{name}: {stderr}");
        assert!(!stderr.contains("__ldx_mod_"), "{name}: {stderr}");
    }
}
