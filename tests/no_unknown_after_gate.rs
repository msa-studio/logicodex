//! Stage B PR-25 (A25-2, AUD4-03): no `TypeKind::Unknown` survives the gate.
//!
//! For every program of the A25-1 corpus (the B-Q1 corpus helper) that
//! `check --target t` accepts, lower it in-process exactly as the CLI does and
//! assert that no expression, local, parameter, return, field, element or
//! payload type resolves to `TypeKind::Unknown`. Positive HIR-node counts are
//! printed and asserted per target. The four focused probes below must each be
//! rejected by `check` with an existing key.

#[path = "support/mod.inc"]
mod support;

#[path = "support/ldx_categories.inc"]
mod ldx;

use logicodex::hir::{HirBlock, HirExpr, HirExprKind, HirItem, HirStmt};
use logicodex::hir::{HirCallableKind, HirCallableSignature, HirCallableValueUse};
use logicodex::types::{CallableId, TypeId, TypeKind, TypeRegistry};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use support::corpus::{build_corpus, cli, lower_file, renders_key, scratch, TARGETS};

struct Walk<'a> {
    callables: &'a HashMap<CallableId, HirCallableSignature>,
    nodes: usize,
    channel_sends: usize,
    unknown: Vec<String>,
}

impl Walk<'_> {
    fn ty(&mut self, types: &TypeRegistry, id: TypeId, what: &str) {
        self.nodes += 1;
        if let Some(found) = unknown_in(types, self.callables, id) {
            self.unknown.push(format!("{what}: {found}"));
        }
    }

    fn block(&mut self, types: &TypeRegistry, block: &HirBlock) {
        for stmt in &block.statements {
            match &stmt.node {
                HirStmt::Let { ty, value, .. } => {
                    self.ty(types, ty.id, "let local");
                    if let Some(value) = value {
                        self.expr(types, value);
                    }
                }
                HirStmt::Assign { target, value } => {
                    self.expr(types, target);
                    self.expr(types, value);
                }
                HirStmt::If {
                    condition,
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.expr(types, condition);
                    self.block(types, then_branch);
                    if let Some(else_branch) = else_branch {
                        self.block(types, else_branch);
                    }
                }
                HirStmt::While { condition, body } => {
                    self.expr(types, condition);
                    self.block(types, body);
                }
                HirStmt::Loop { body } => self.block(types, body),
                HirStmt::UnsafeBlock(body) | HirStmt::HardwareZone(body) => self.block(types, body),
                HirStmt::HardwareDecl { ty, .. } => self.ty(types, ty.id, "hardware local"),
                HirStmt::Expr(expr) => self.expr(types, expr),
                HirStmt::Return(expr) => {
                    if let Some(expr) = expr {
                        self.expr(types, expr);
                    }
                }
                // Validated HIR holds no `match`: the gate has replaced it by branches.
                HirStmt::Match { .. } | HirStmt::Break { .. } | HirStmt::Continue { .. } => {}
            }
        }
    }

    fn expr(&mut self, types: &TypeRegistry, expr: &HirExpr) {
        self.ty(
            types,
            expr.ty.id,
            &format!("expression {:?}", variant(&expr.kind)),
        );
        // Exhaustive and field-complete (no `..`): a new variant or field must
        // be classified here before this test compiles. `channel_name` /
        // `actor_name` / `field_name` are names, `callee` / `actor_callable`
        // are callable ids, `Local`/`Global` are symbol ids: none carries a type.
        match &expr.kind {
            HirExprKind::Literal(_)
            | HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::FunctionRef { callable: _ }
            | HirExprKind::OptionNone
            | HirExprKind::Yield
            | HirExprKind::Join { actor_name: _ }
            | HirExprKind::ChannelTryRecv { channel_name: _ } => {}
            HirExprKind::Binary { left, op: _, right } => {
                self.expr(types, left);
                self.expr(types, right);
            }
            HirExprKind::Unary { op: _, expr }
            | HirExprKind::ResultOk { value: expr }
            | HirExprKind::ResultErr { value: expr }
            | HirExprKind::OptionSome { value: expr }
            | HirExprKind::ChannelCreate { capacity: expr }
            | HirExprKind::ChannelRecv { channel: expr }
            | HirExprKind::ChannelTrySend {
                channel_name: _,
                value: expr,
            }
            | HirExprKind::Sleep { duration_ms: expr }
            | HirExprKind::ChannelTimeoutRecv {
                channel_name: _,
                timeout_ms: expr,
            } => self.expr(types, expr),
            HirExprKind::Cast { expr, target } => {
                self.ty(types, target.id, "cast target");
                self.expr(types, expr);
            }
            HirExprKind::Try { value, plan, .. } => {
                self.expr(types, value);
                if let Some(plan) = plan {
                    self.expr(types, &plan.test);
                    if let Some(failure) = &plan.failure {
                        self.expr(types, failure);
                    }
                    self.expr(types, &plan.payload);
                }
            }
            HirExprKind::CallRef { callee, args, .. } => {
                self.expr(types, callee);
                for arg in args {
                    self.expr(types, arg);
                }
            }
            HirExprKind::Call { callee: _, args }
            | HirExprKind::Spawn {
                actor_name: _,
                actor_callable: _,
                args,
            } => {
                for arg in args {
                    self.expr(types, arg);
                }
            }
            HirExprKind::Field {
                base,
                field_index: _,
                field_name: _,
            } => self.expr(types, base),
            HirExprKind::Part {
                base,
                start,
                end,
                inclusive: _,
                root: _,
            } => {
                self.expr(types, base);
                self.expr(types, start);
                self.expr(types, end);
            }
            HirExprKind::Index { base, index } => {
                self.expr(types, base);
                self.expr(types, index);
            }
            HirExprKind::ArrayFill { value } => self.expr(types, value),
            HirExprKind::ArrayLiteral { elements } => {
                for element in elements {
                    self.expr(types, element);
                }
            }
            HirExprKind::ChannelSend { channel, value } => {
                self.channel_sends += 1;
                self.expr(types, channel);
                self.expr(types, value);
            }
        }
    }
}

fn variant(kind: &HirExprKind) -> String {
    format!("{kind:?}")
        .split(['{', '(', ' '])
        .next()
        .unwrap_or("")
        .to_string()
}

/// A path to an `Unknown` inside `id` (through pointers, options, results and
/// arrays), or `None`. The traversal has no depth limit: it is an explicit
/// worklist with a visited set, so a cyclic registry still terminates after
/// every reachable type was examined.
fn unknown_in(
    types: &TypeRegistry,
    callables: &HashMap<CallableId, HirCallableSignature>,
    id: TypeId,
) -> Option<String> {
    let mut seen = HashSet::new();
    let mut pending = vec![id];
    while let Some(id) = pending.pop() {
        if !seen.insert(id.0) {
            continue;
        }
        match types.get(id) {
            None => return Some(format!("TypeId({}) is not in the registry", id.0)),
            Some(TypeKind::Unknown) => return Some("TypeKind::Unknown".to_string()),
            Some(TypeKind::Pointer { pointee, .. }) => pending.push(*pointee),
            Some(TypeKind::Option { some }) => pending.push(*some),
            Some(TypeKind::Result { ok, err }) => {
                pending.push(*ok);
                pending.push(*err);
            }
            Some(TypeKind::Array { element, .. }) | Some(TypeKind::Slice { element }) => {
                pending.push(*element)
            }
            Some(TypeKind::FunctionRef {
                params,
                return_type,
            }) => {
                pending.extend(params.iter().map(|(_, ty)| *ty));
                pending.push(*return_type);
            }
            Some(TypeKind::Function(callable)) => match callables.get(callable) {
                Some(signature) => {
                    pending.extend(signature.params.iter().copied());
                    pending.push(signature.return_type);
                }
                None => {
                    return Some(format!(
                        "function type CallableId({}) has no signature",
                        callable.0
                    ))
                }
            },
            Some(
                TypeKind::Primitive(_)
                | TypeKind::Struct(_)
                | TypeKind::Enum(_)
                | TypeKind::OwnedText { .. }
                | TypeKind::TextView
                | TypeKind::Channel
                | TypeKind::Never,
            ) => {}
        }
    }
    None
}

fn walk_lowered(lowered: &support::corpus::Lowered) -> Walk<'_> {
    let types = &lowered.types;
    let mut walk = Walk {
        callables: &lowered.module.callable_signatures,
        nodes: 0,
        channel_sends: 0,
        unknown: Vec::new(),
    };
    for item in &lowered.module.module.items {
        match &item.node {
            HirItem::Function(function) => {
                walk.ty(
                    types,
                    function.return_type.id,
                    &format!("return of {}", function.name),
                );
                for param in &function.params {
                    walk.ty(
                        types,
                        param.ty.id,
                        &format!("parameter of {}", function.name),
                    );
                }
                walk.block(types, &function.body);
            }
            HirItem::Struct(decl) => {
                for field in &decl.fields {
                    walk.ty(
                        types,
                        field.ty.id,
                        &format!("field {}.{}", decl.name, field.name),
                    );
                }
            }
            HirItem::Enum(decl) => {
                for variant in &decl.variants {
                    for payload in &variant.payload {
                        walk.ty(types, payload.id, &format!("enum payload {}", variant.name));
                    }
                }
            }
            HirItem::ExternFunction(function) => {
                walk.ty(
                    types,
                    function.return_type,
                    &format!("extern return {}", function.name),
                );
                for param in &function.params {
                    walk.ty(
                        types,
                        *param,
                        &format!("extern parameter of {}", function.name),
                    );
                }
            }
            HirItem::Const(decl) => walk.ty(types, decl.ty.id, &format!("const {}", decl.name)),
        }
    }
    walk
}

#[test]
fn no_unknown_type_reaches_codegen_for_the_whole_corpus() {
    let work = scratch("no_unknown");
    let (items, _) = build_corpus(&work);

    // One lowering walk per program; the target only decides acceptance.
    let walks: Mutex<HashMap<std::path::PathBuf, Result<(usize, Vec<String>), String>>> =
        Mutex::new(HashMap::new());
    let per_target: Mutex<BTreeMap<&'static str, (usize, usize)>> = Mutex::new(BTreeMap::new());
    let failures: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::SeqCst);
                let Some(item) = items.get(at) else { break };
                let (checked, _) = cli(&["check", "--target", item.target], &item.path, None);
                if !checked {
                    continue;
                }
                let result = {
                    let mut walks = walks.lock().expect("walks");
                    walks
                        .entry(item.path.clone())
                        .or_insert_with(|| {
                            lower_file(&item.path).map(|l| {
                                let walk = walk_lowered(&l);
                                (walk.nodes, walk.unknown)
                            })
                        })
                        .clone()
                };
                match result {
                    Ok((nodes, unknown)) => {
                        let mut per_target = per_target.lock().expect("targets");
                        let entry = per_target.entry(item.target).or_default();
                        entry.0 += 1;
                        entry.1 += nodes;
                        if !unknown.is_empty() {
                            failures.lock().expect("failures").push(format!(
                                "UNKNOWN reaches the gate's accepted set: target={} program={} seed={}\n  {}{}",
                                item.target,
                                item.label,
                                support::property_seed(),
                                unknown.join("\n  "),
                                item.text.as_ref().map(|t| format!("\n{t}")).unwrap_or_default()
                            ));
                        }
                    }
                    Err(e) => failures.lock().expect("failures").push(format!(
                        "check accepted but in-process lowering failed: target={} program={}: {e}",
                        item.target, item.label
                    )),
                }
            });
        }
    });
    let _ = fs::remove_dir_all(&work);

    let per_target = per_target.into_inner().expect("targets");
    println!("no_unknown: target accepted_programs hir_type_nodes");
    for (target, (programs, nodes)) in &per_target {
        println!("no_unknown: {target} {programs} {nodes}");
    }
    let failures = failures.into_inner().expect("failures");
    assert!(
        failures.is_empty(),
        "{} Unknown escapes (A25-1 Q25-7: stop and report)\n{}",
        failures.len(),
        failures.join("\n----\n")
    );
    for target in TARGETS {
        let (programs, nodes) = per_target.get(target).copied().unwrap_or((0, 0));
        assert!(
            programs > 0 && nodes > 0,
            "vacuous: {target} has {programs} programs, {nodes} nodes"
        );
    }
}

/// A26b4-2 Blocker 5: the inline channel programs are in the corpus walked above
/// (source `7-inline-channel`); this prints their HIR node counts and asserts that
/// each is accepted, contains a channel send, and has no `Unknown`.
#[test]
fn inline_channel_programs_are_walked_with_positive_node_counts() {
    let work = scratch("no_unknown_channel");
    let (items, _) = build_corpus(&work);
    let channel: Vec<_> = items
        .iter()
        .filter(|item| item.source == "7-inline-channel" && item.target == "native")
        .collect();
    assert_eq!(channel.len(), support::corpus::INLINE_CHANNEL.len());
    for item in channel {
        let (checked, out) = cli(&["check", "--target", item.target], &item.path, None);
        assert!(checked, "{} must pass check\n{out}", item.label);
        let lowered = lower_file(&item.path).expect("lower channel program");
        let walk = walk_lowered(&lowered);
        assert!(walk.nodes > 0, "{}: vacuous walk", item.label);
        assert!(
            walk.channel_sends > 0,
            "{}: no ChannelSend node was visited",
            item.label
        );
        assert!(
            walk.unknown.is_empty(),
            "{}: {:?}",
            item.label,
            walk.unknown
        );
        println!(
            "no_unknown: channel program {} hir_type_nodes={} channel_sends={}",
            item.label, walk.nodes, walk.channel_sends
        );
    }
    let _ = fs::remove_dir_all(&work);
}

/// A25-2 §2: each probe must be rejected on every target with an existing key.
/// `code` is the structural `code:` line; `key` is a catalog key rendered in the
/// output.
const PROBES: [(&str, &str, &str, &str); 4] = [
    (
        "missing struct field `s.nope`",
        "struct S begin\n    a: I64;\nend\nfunction main() -> I64 begin\n    let s: S = S(1);\n    return s.nope;\nend\n",
        "code: TypeMismatch",
        "semantic_gate.struct_field_not_found",
    ),
    (
        "untyped `let x;` used as a value",
        "function main() -> I64 begin\n    let x;\n    return x;\nend\n",
        "",
        "parser.expected_token",
    ),
    (
        "call with no registered return type used as a value",
        "function main() -> I64 begin\n    UNSAFE begin\n        let y: I64 = ext(1);\n        return y;\n    end\n    return 0;\nend\nextern \"C\" fn ext(a: I64);\n",
        "code: TypeMismatch",
        "semantic_gate.unit_call_used_as_value",
    ),
    (
        "untyped HardwareDecl used as a value",
        "HW h: Nope = addr 4096;\nfunction main() -> I64 begin\n    return h;\nend\n",
        "code: UnknownType",
        "hir.type_not_found",
    ),
];

#[test]
fn unknown_producing_probes_are_rejected() {
    let dir = scratch("no_unknown_probes");
    for (index, (name, source, code, key)) in PROBES.iter().enumerate() {
        let path = dir.join(format!("probe_{index}.ldx"));
        fs::write(&path, source).expect("write probe");
        for target in TARGETS {
            let (accepted, out) = cli(&["check", "--target", target], &path, None);
            let out = ldx::categories(&out);
            assert!(
                !accepted,
                "probe `{name}` was ACCEPTED on {target} (stop: A25-1 Q25-7)\n{out}"
            );
            if !code.is_empty() {
                assert!(
                    out.lines().any(|l| l.trim() == *code),
                    "probe `{name}` on {target}: no `{code}` line\n{out}"
                );
            }
            if !key.is_empty() {
                assert!(
                    renders_key(&out, key),
                    "probe `{name}` on {target}: no catalog key {key}\n{out}"
                );
            }
        }
        println!("no_unknown: probe `{name}` rejected on all targets");
    }
    let _ = fs::remove_dir_all(&dir);
}

fn signature(id: u32, params: Vec<TypeId>, return_type: TypeId) -> HirCallableSignature {
    HirCallableSignature {
        callable: CallableId(id),
        name: format!("f{id}"),
        kind: HirCallableKind::UserExtern,
        param_enums: vec![None; params.len()],
        param_modes: vec![logicodex::ast::ParamMode::Let; params.len()],
        params,
        return_type,
        return_enum: None,
        is_variadic: false,
        value_use: HirCallableValueUse::Value,
    }
}

#[test]
fn function_types_are_traversed_through_their_signatures() {
    let mut types = TypeRegistry::new();
    let unknown = types.intern(TypeKind::Unknown);
    let ok = types.intern(TypeKind::Never);
    let mut callables = HashMap::new();
    callables.insert(CallableId(1), signature(1, vec![unknown], ok));
    callables.insert(CallableId(2), signature(2, vec![ok], unknown));
    callables.insert(CallableId(3), signature(3, vec![ok], ok));
    for (id, expect_unknown) in [(1, true), (2, true), (3, false)] {
        let f = types.intern(TypeKind::Function(CallableId(id)));
        let nested = types.intern(TypeKind::Pointer {
            pointee: f,
            mutability: logicodex::types::Mutability::Immutable,
        });
        for ty in [f, nested] {
            assert_eq!(
                unknown_in(&types, &callables, ty).is_some(),
                expect_unknown,
                "callable {id}"
            );
        }
    }
    let missing = types.intern(TypeKind::Function(CallableId(99)));
    assert!(
        unknown_in(&types, &callables, missing).is_some(),
        "a function type without a signature must fail closed"
    );
}
