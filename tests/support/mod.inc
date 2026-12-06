//! Stage B PR-25 (A25-1 Q25-1): deterministic hand-rolled program generator.
//!
//! No dependency: a fixed-seed splitmix64 PRNG drives three grammars
//! (affine, text, scalar boundary). `LOGICODEX_PROPERTY_CASES` (default 256, minimum 64; invalid or smaller values fail)
//! and `LOGICODEX_PROPERTY_SEED` (default 1) select the run. A failing case
//! must print the seed, the case index and the full source.

#![allow(dead_code)]

#[path = "corpus.inc"]
pub mod corpus;

use std::fmt::Write as _;

pub const DEFAULT_CASES: usize = 256;
pub const DEFAULT_SEED: u64 = 1;

/// Smallest configured case count that still exercises every category (both
/// affine labels, passing and failing text programs); anything lower would
/// let a property test pass vacuously.
pub const MIN_CASES: usize = 64;

fn env_number<T: std::str::FromStr>(name: &str, default: T) -> T {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => default,
        Err(error) => panic!("{name} is not usable: {error}"),
        Ok(value) => value
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("{name}={value:?} is not a number")),
    }
}

/// `LOGICODEX_PROPERTY_CASES`; fails closed on an unparsable value or one below
/// `MIN_CASES` (so `0` can never make a property test vacuous).
pub fn property_cases() -> usize {
    let cases = env_number("LOGICODEX_PROPERTY_CASES", DEFAULT_CASES);
    assert!(
        cases >= MIN_CASES,
        "LOGICODEX_PROPERTY_CASES={cases} is below the minimum {MIN_CASES}: a smaller run is vacuous"
    );
    cases
}

pub fn property_seed() -> u64 {
    env_number("LOGICODEX_PROPERTY_SEED", DEFAULT_SEED)
}

/// splitmix64.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// The generator for case `index` of a run seeded with `seed`.
    pub fn for_case(seed: u64, index: usize) -> Self {
        let mut mix = Rng(seed ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let _ = mix.next();
        mix
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` (`n > 0`).
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub fn range(&mut self, lo: usize, hi_inclusive: usize) -> usize {
        lo + self.below(hi_inclusive - lo + 1)
    }

    pub fn chance(&mut self, num: usize, den: usize) -> bool {
        self.below(den) < num
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

// ---------------------------------------------------------------------------
// Affine grammar (`STR[8]` is the affine type).
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Label {
    /// The model says the program uses a value after a (possible) move.
    Uam,
    Clean,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    Live,
    Moved,
    Maybe,
}

fn join(a: Slot, b: Slot) -> Slot {
    if a == b {
        a
    } else {
        Slot::Maybe
    }
}

#[derive(Clone, Debug)]
enum Stmt {
    /// `let vN: STR[8] = "ab"` (false) or `mk()` (true).
    Decl(usize, bool),
    /// `let vN: STR[8] = vS;` moves `vS`.
    Move(usize, usize),
    /// `let rN: I64 = text_len(vS);` reads `vS`.
    Len(usize, usize),
    /// `let rN: I64 = peek(vS);` reads `vS`.
    Peek(usize, usize),
    /// `let rN: I64 = eat(vS);` moves `vS`.
    Eat(usize, usize),
    /// `let vN: STR[8] = relay(vS);` moves `vS`.
    Relay(usize, usize),
    /// `text_append(vS, "c");` reads `vS`.
    Append(usize),
    If(Vec<Stmt>, Option<Vec<Stmt>>),
    /// `while iN < 2` over the body.
    While(usize, Vec<Stmt>),
}

pub struct AffineProgram {
    pub source: String,
    pub label: Label,
}

const AFFINE_PRELUDE: &str = "function eat(SINK t: STR[8]) -> I64 begin\n    return text_len(t);\nend\nfunction peek(t: STR[8]) -> I64 begin\n    return text_len(t);\nend\nfunction relay(SINK t: STR[8]) -> STR[8] begin\n    return t;\nend\nfunction mk() -> STR[8] begin\n    return \"ab\";\nend\n";

type State = Vec<(usize, Slot)>;

fn slot(state: &State, v: usize) -> Slot {
    state.iter().find(|(id, _)| *id == v).expect("var").1
}

fn set_slot(state: &mut State, v: usize, s: Slot) {
    state.iter_mut().find(|(id, _)| *id == v).expect("var").1 = s;
}

fn join_states(a: &State, b: &State) -> State {
    a.iter().map(|(v, s)| (*v, join(*s, slot(b, *v)))).collect()
}

fn touch(state: &mut State, uam: &mut bool, v: usize, consume: bool) {
    if slot(state, v) != Slot::Live {
        *uam = true;
    }
    if consume {
        set_slot(state, v, Slot::Moved);
    }
}

/// The model: walk `stmts`, return true when any read or move touches a value
/// that is `Moved` or `Maybe`. Loop bodies run twice (back edge).
fn model(stmts: &[Stmt], state: &mut State, uam: &mut bool) {
    for stmt in stmts {
        match stmt {
            Stmt::Decl(n, _) => state.push((*n, Slot::Live)),
            Stmt::Move(n, s) | Stmt::Relay(n, s) => {
                touch(state, uam, *s, true);
                state.push((*n, Slot::Live));
            }
            Stmt::Len(_, s) | Stmt::Peek(_, s) | Stmt::Append(s) => touch(state, uam, *s, false),
            Stmt::Eat(_, s) => touch(state, uam, *s, true),
            Stmt::If(then, other) => {
                let before = state.clone();
                model(then, state, uam);
                let after_then = restrict(state, &before);
                let after_else = match other {
                    Some(other) => {
                        *state = before.clone();
                        model(other, state, uam);
                        restrict(state, &before)
                    }
                    None => before.clone(),
                };
                *state = join_states(&after_then, &after_else);
            }
            Stmt::While(_, body) => {
                let before = state.clone();
                model(body, state, uam);
                let after1 = restrict(state, &before);
                let mut entry = join_states(&before, &after1);
                model(body, &mut entry, uam);
                *state = join_states(&before, &after1);
            }
        }
    }
}

/// Drop variables declared inside the block, keeping the outer ones.
fn restrict(state: &State, outer: &State) -> State {
    outer.iter().map(|(v, _)| (*v, slot(state, *v))).collect()
}

struct AffineGen<'a> {
    rng: &'a mut Rng,
    next_var: usize,
    /// Visible variables and their first-pass state (steers clean generation).
    visible: State,
    allow_uam: bool,
}

impl AffineGen<'_> {
    fn fresh(&mut self) -> usize {
        self.next_var += 1;
        self.next_var - 1
    }

    fn pick_var(&mut self) -> Option<usize> {
        let cands: Vec<usize> = self
            .visible
            .iter()
            .filter(|(_, s)| self.allow_uam || *s == Slot::Live)
            .map(|(v, _)| *v)
            .collect();
        if cands.is_empty() {
            None
        } else {
            Some(*self.rng.pick(&cands))
        }
    }

    fn block(&mut self, depth: usize, in_loop: bool) -> Vec<Stmt> {
        let scope = self.visible.clone();
        let mut out = Vec::new();
        for _ in 0..self.rng.range(1, 3) {
            out.push(self.stmt(depth, in_loop));
        }
        self.visible = restrict(&self.visible, &scope);
        out
    }

    fn stmt(&mut self, depth: usize, in_loop: bool) -> Stmt {
        let Some(src) = self.pick_var() else {
            let n = self.fresh();
            self.visible.push((n, Slot::Live));
            return Stmt::Decl(n, false);
        };
        let compound = if depth >= 2 { 0 } else { 2 };
        match self.rng.below(7 + compound) {
            0 => {
                let n = self.fresh();
                self.visible.push((n, Slot::Live));
                Stmt::Decl(n, self.rng.chance(1, 2))
            }
            1 => {
                let n = self.fresh();
                set_slot(&mut self.visible, src, Slot::Moved);
                self.visible.push((n, Slot::Live));
                Stmt::Move(n, src)
            }
            2 => Stmt::Len(self.fresh(), src),
            3 => Stmt::Peek(self.fresh(), src),
            4 => {
                set_slot(&mut self.visible, src, Slot::Moved);
                Stmt::Eat(self.fresh(), src)
            }
            5 => {
                let n = self.fresh();
                set_slot(&mut self.visible, src, Slot::Moved);
                self.visible.push((n, Slot::Live));
                Stmt::Relay(n, src)
            }
            6 => Stmt::Append(src),
            7 => {
                let before = self.visible.clone();
                let then = self.block(depth + 1, in_loop);
                self.visible = before.clone();
                let other = self
                    .rng
                    .chance(1, 2)
                    .then(|| self.block(depth + 1, in_loop));
                let stmt = Stmt::If(then, other);
                self.visible = before;
                self.apply(&stmt)
            }
            _ => {
                if in_loop {
                    return Stmt::Len(self.fresh(), src);
                }
                let counter = self.fresh();
                let before = self.visible.clone();
                let body = self.block(depth + 1, true);
                let stmt = Stmt::While(counter, body);
                self.visible = before;
                self.apply(&stmt)
            }
        }
    }

    /// Update the steering state with the model's view of a compound statement.
    fn apply(&mut self, stmt: &Stmt) -> Stmt {
        let mut ignored = false;
        model(std::slice::from_ref(stmt), &mut self.visible, &mut ignored);
        stmt.clone()
    }
}

fn render(stmts: &[Stmt], depth: usize, out: &mut String) {
    let pad = "    ".repeat(depth + 1);
    for stmt in stmts {
        match stmt {
            Stmt::Decl(n, false) => {
                let _ = writeln!(out, "{pad}let v{n}: STR[8] = \"ab\";");
            }
            Stmt::Decl(n, true) => {
                let _ = writeln!(out, "{pad}let v{n}: STR[8] = mk();");
            }
            Stmt::Move(n, s) => {
                let _ = writeln!(out, "{pad}let v{n}: STR[8] = v{s};");
            }
            Stmt::Len(n, s) => {
                let _ = writeln!(out, "{pad}let r{n}: I64 = text_len(v{s});");
            }
            Stmt::Peek(n, s) => {
                let _ = writeln!(out, "{pad}let r{n}: I64 = peek(v{s});");
            }
            Stmt::Eat(n, s) => {
                let _ = writeln!(out, "{pad}let r{n}: I64 = eat(v{s});");
            }
            Stmt::Relay(n, s) => {
                let _ = writeln!(out, "{pad}let v{n}: STR[8] = relay(v{s});");
            }
            Stmt::Append(s) => {
                let _ = writeln!(out, "{pad}text_append(v{s}, \"c\");");
            }
            Stmt::If(then, other) => {
                let _ = writeln!(out, "{pad}if flag > 0 begin");
                render(then, depth + 1, out);
                if let Some(other) = other {
                    let _ = writeln!(out, "{pad}end else begin");
                    render(other, depth + 1, out);
                }
                let _ = writeln!(out, "{pad}end");
            }
            Stmt::While(n, body) => {
                let _ = writeln!(out, "{pad}let c{n}: I64 = 0;");
                let _ = writeln!(out, "{pad}while c{n} < 2 begin");
                render(body, depth + 1, out);
                let _ = writeln!(out, "{pad}    c{n} = c{n} + 1;");
                let _ = writeln!(out, "{pad}end");
            }
        }
    }
}

/// One affine program. Half the cases are steered towards clean programs, half
/// may touch any variable; the label always comes from the model.
pub fn affine_program(rng: &mut Rng) -> AffineProgram {
    let allow_uam = rng.chance(1, 2);
    let mut gen = AffineGen {
        rng,
        next_var: 2,
        visible: vec![(0, Slot::Live), (1, Slot::Live)],
        allow_uam,
    };
    let mut stmts = vec![Stmt::Decl(0, false), Stmt::Decl(1, true)];
    for _ in 0..gen.rng.range(2, 7) {
        stmts.push(gen.stmt(0, false));
    }
    let mut state = State::new();
    let mut uam = false;
    model(&stmts, &mut state, &mut uam);
    let mut source = String::from(AFFINE_PRELUDE);
    source.push_str("function main() -> I64 begin\n    let flag: I64 = 1;\n");
    render(&stmts, 0, &mut source);
    source.push_str("    return 0;\nend\n");
    AffineProgram {
        source,
        label: if uam { Label::Uam } else { Label::Clean },
    }
}

// ---------------------------------------------------------------------------
// Text grammar and its reference model.
// ---------------------------------------------------------------------------

/// A runtime failure; the discriminant is the runtime id (`logicodex-rt:<id>`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    Capacity = 1002,
    Range = 1003,
    Scalar = 1004,
    InvalidByte = 1005,
}

pub struct TextSequence {
    /// Capacity `N` of the destination `STR[N]`.
    pub capacity: usize,
    /// Number of (text, length, scalar count) triples printed.
    pub observations: usize,
    pub source: String,
    /// Expected stdout up to the failing step (or the whole sequence).
    pub stdout: Vec<u8>,
    /// Set when the sequence ends in a step that must fail.
    pub failure: Option<Failure>,
}

const SRC_TEXTS: [&str; 6] = ["", "a", "hello", "h\u{e9}llo", "ab\u{20ac}", "xyz"];

fn is_boundary(bytes: &[u8], i: usize) -> bool {
    i == bytes.len() || (bytes[i] & 0xC0) != 0x80
}

fn scalar_count(bytes: &[u8]) -> usize {
    bytes.iter().filter(|b| (**b & 0xC0) != 0x80).count()
}

/// One sequence of `steps` text operations over `d{k}` (`STR[cap]`) and the
/// read-only source `s{k}`. When `fail_last` is set the final step fails with
/// exactly one cause. The Rust model below is the oracle for the stdout.
pub fn text_sequence(rng: &mut Rng, k: usize, steps: usize, fail_last: bool) -> TextSequence {
    let cap = *rng.pick(&[8usize, 16, 24, 32]);
    let src_text = *rng.pick(&SRC_TEXTS);
    let s = src_text.as_bytes();
    let mut d: Vec<u8> = Vec::new();
    let mut code = String::new();
    let mut stdout: Vec<u8> = Vec::new();
    let mut observations = 0;
    let _ = writeln!(code, "    let s{k}: STR[16] = \"{src_text}\";");
    let _ = writeln!(code, "    let d{k}: STR[{cap}] = \"\";");

    for _ in 0..steps {
        let step = match rng.below(7) {
            0 => {
                let lit = *rng.pick(&["", "a", "bc", "\u{e9}", "xyz"]);
                (d.len() + lit.len() <= cap).then(|| {
                    d.extend_from_slice(lit.as_bytes());
                    format!("    text_append(d{k}, \"{lit}\");\n")
                })
            }
            1 => {
                let v = *rng.pick(&[0i64, 7, -5, 123456, i64::MAX, i64::MIN]);
                let digits = v.to_string();
                (d.len() + digits.len() <= cap).then(|| {
                    d.extend_from_slice(digits.as_bytes());
                    let arg = if v == i64::MIN {
                        "-9223372036854775807 - 1".to_string()
                    } else {
                        v.to_string()
                    };
                    format!("    text_append_i64(d{k}, {arg});\n")
                })
            }
            2 => {
                let b = *rng.pick(&[0u8, 65, 90, 127]);
                (d.len() < cap).then(|| {
                    d.push(b);
                    format!("    text_push_byte(d{k}, {b});\n")
                })
            }
            3 => (s.len() <= cap).then(|| {
                d = s.to_vec();
                format!("    text_copy(d{k}, s{k});\n")
            }),
            4 => {
                let mut picks = Vec::new();
                for a in 0..=s.len() {
                    for b in a..=s.len() {
                        if is_boundary(s, a) && is_boundary(s, b) && b - a <= cap {
                            picks.push((a, b));
                        }
                    }
                }
                let (a, b) = *rng.pick(&picks);
                d = s[a..b].to_vec();
                Some(format!("    text_slice(d{k}, s{k}, {a}, {b});\n"))
            }
            5 => {
                d.clear();
                Some(format!("    text_clear(d{k});\n"))
            }
            _ => (d.len() + s.len() <= cap).then(|| {
                d.extend_from_slice(s);
                format!("    text_append(d{k}, s{k});\n")
            }),
        };
        let Some(step) = step else { continue };
        code.push_str(&step);
        observe(&mut code, &mut stdout, k, &d);
        observations += 1;
    }

    let mut failure = None;
    if fail_last {
        // Collect the failing steps this state allows; each has one cause.
        let mut options: Vec<(Failure, String)> = Vec::new();
        options.push((
            Failure::Range,
            format!("    let b{k}: I64 = text_byte_at(d{k}, {});\n", d.len()),
        ));
        if d.len() < cap {
            let bad = *rng.pick(&["128", "200", "255", "256", "-1"]);
            options.push((
                Failure::InvalidByte,
                format!("    text_push_byte(d{k}, {bad});\n"),
            ));
        }
        if !d.is_empty() && cap - d.len() < 16 {
            let lit = "q".repeat(cap - d.len() + 1);
            options.push((
                Failure::Capacity,
                format!("    text_append(d{k}, \"{lit}\");\n"),
            ));
        }
        if let Some(inside) = (0..=s.len()).find(|i| !is_boundary(s, *i)) {
            options.push((
                Failure::Scalar,
                format!("    text_slice(d{k}, s{k}, 0, {inside});\n"),
            ));
        }
        options.push((
            Failure::Range,
            format!("    text_slice(d{k}, s{k}, {}, 0);\n", s.len().min(1)),
        ));
        let (kind, text) = rng.pick(&options).clone();
        // `slice(1, 0)` on an empty source has start 0 == end 0 (valid); only
        // keep that option when start > end.
        let valid = kind != Failure::Range || !text.contains("text_slice") || !s.is_empty();
        if valid {
            code.push_str(&text);
            failure = Some(kind);
        } else {
            code.push_str(&format!(
                "    let b{k}: I64 = text_byte_at(d{k}, {});\n",
                d.len()
            ));
            failure = Some(Failure::Range);
        }
    }
    TextSequence {
        capacity: cap,
        observations,
        source: code,
        stdout,
        failure,
    }
}

fn observe(code: &mut String, stdout: &mut Vec<u8>, k: usize, d: &[u8]) {
    let _ = writeln!(
        code,
        "    print(d{k});\n    print(text_len(d{k}));\n    print(text_scalar_count(d{k}));"
    );
    stdout.extend_from_slice(d);
    stdout.push(b'\n');
    stdout.extend_from_slice(format!("{}\n{}\n", d.len(), scalar_count(d)).as_bytes());
}

/// Wrap statements into `main`.
pub fn main_wrap(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}    return 0;\nend\n")
}

// ---------------------------------------------------------------------------
// Scalar-boundary grammar (Bool and every numeric type).
// ---------------------------------------------------------------------------

const SCALARS: [(&str, &[&str]); 11] = [
    ("Bool", &["true", "false"]),
    ("I8", &["7", "-3", "0"]),
    ("I16", &["7", "-300", "0"]),
    ("I32", &["7", "-70000", "0"]),
    ("I64", &["-7", "9", "0"]),
    ("U8", &["200", "0", "7"]),
    ("U16", &["60000", "0", "7"]),
    ("U32", &["4000000000", "0", "7"]),
    ("U64", &["18446744073709551615u64", "0u64", "7u64"]),
    ("F32", &["7.5f32", "0.0f32"]),
    ("F64", &["7.5", "-0.0"]),
];

const BOUNDARY_NAMES: [&str; 8] = [
    "return",
    "parameter",
    "call_result",
    "local",
    "struct_field",
    "array_element",
    "option_payload",
    "result_payload",
];

/// A program holding one scalar at one boundary. `main` only branches on
/// `Bool` values and otherwise discards the scalar, so the program is valid
/// for every type without per-type comparison casts.
pub fn scalar_boundary_program(rng: &mut Rng) -> String {
    let (ty, lits) = *rng.pick(&SCALARS);
    let lit = *rng.pick(lits);
    let boundary = BOUNDARY_NAMES[rng.below(BOUNDARY_NAMES.len())];
    let bool_ty = ty == "Bool";
    // A value of type `ty` in `main`, consumed by a harmless statement.
    let consume = |var: &str| -> String {
        if bool_ty {
            format!("    if {var} begin return 1; end\n")
        } else {
            format!("    let copy_{var}: {ty} = {var};\n")
        }
    };
    match boundary {
        "return" => format!(
            "function r() -> {ty} begin\n    return {lit};\nend\nfunction main() -> I64 begin\n    let v: {ty} = r();\n{}    return 0;\nend\n",
            consume("v")
        ),
        "parameter" => format!(
            "function p(v: {ty}) -> {ty} begin\n    return v;\nend\nfunction main() -> I64 begin\n    let a: {ty} = {lit};\n    let b: {ty} = p(a);\n{}    return 0;\nend\n",
            consume("b")
        ),
        "call_result" => format!(
            "function r() -> {ty} begin\n    return {lit};\nend\nfunction id(v: {ty}) -> {ty} begin\n    return v;\nend\nfunction main() -> I64 begin\n    let v: {ty} = id(r());\n{}    return 0;\nend\n",
            consume("v")
        ),
        "local" => format!(
            "function main() -> I64 begin\n    let a: {ty} = {lit};\n    let b: {ty} = a;\n{}    return 0;\nend\n",
            consume("b")
        ),
        "struct_field" => format!(
            "struct Box begin\n    pad: U8;\n    v: {ty};\nend\nfunction main() -> I64 begin\n    let b: Box = Box(1, {lit});\n    let v: {ty} = b.v;\n{}    return 0;\nend\n",
            consume("v")
        ),
        "array_element" => format!(
            "function main() -> I64 begin\n    let a: {ty} = {lit};\n    let xs: [{ty}; 2] = [a, a];\n    let v: {ty} = xs[1];\n{}    return 0;\nend\n",
            consume("v")
        ),
        "option_payload" => format!(
            "function mo() -> Option<{ty}> begin\n    let a: {ty} = {lit};\n    return Some(a);\nend\nfunction main() -> I64 begin\n    let o: Option<{ty}> = mo();\n    match o begin\n        Some(v) => begin\n            let w: {ty} = v;\n        end,\n        None => begin\n            return 0;\n        end\n    end\n    return 0;\nend\n"
        ),
        _ => format!(
            "function mr() -> Result<{ty}, I64> begin\n    let a: {ty} = {lit};\n    return Ok(a);\nend\nfunction main() -> I64 begin\n    let r: Result<{ty}, I64> = mr();\n    match r begin\n        Ok(v) => begin\n            let w: {ty} = v;\n        end,\n        Err(e) => begin\n            return 0;\n        end\n    end\n    return 0;\nend\n"
        ),
    }
}

/// Bool-returning and Bool-taking functions (the A18-1 class), with branches.
pub fn bool_program(rng: &mut Rng) -> String {
    let n = rng.range(1, 3);
    let mut src = String::new();
    for i in 0..n {
        let cmp = *rng.pick(&[">", "<", "==", "!="]);
        let k = rng.below(9);
        let _ = writeln!(
            src,
            "function flag{i}(a: I64) -> Bool begin\n    if a {cmp} {k} begin\n        return true;\n    end\n    return false;\nend\nfunction pick{i}(b: Bool) -> Bool begin\n    return b;\nend"
        );
    }
    src.push_str("function main() -> I64 begin\n    let n: I64 = 0;\n");
    for i in 0..n {
        let arg = rng.below(9);
        let _ = writeln!(
            src,
            "    let b{i}: Bool = pick{i}(flag{i}({arg}));\n    if b{i} begin n = n + 1; end"
        );
    }
    src.push_str("    return n;\nend\n");
    src
}
