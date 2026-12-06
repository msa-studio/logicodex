#![no_main]
//! Stage B PR-25 (A25-1 Q25-10): `memory_affine`.
//!
//! The fuzz bytes drive a hand-written decoder (no `arbitrary`) that builds a
//! program from a fixed move/use/branch/loop/call template grammar and keeps its
//! own model of use-after-move. Oracle: no panic anywhere in lexer, parser, HIR
//! lowering or `semantic_gate`; the gate rejects whenever the decoder's model says
//! use-after-move, and accepts whenever the model says the program is clean.
//! Lexer -> `semantic_gate` only, in-process; no LLVM.

use libfuzzer_sys::fuzz_target;
use std::fmt::Write as _;

/// Byte stream: `below(n)` consumes one byte (0 once the input is exhausted).
struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bytes<'_> {
    fn below(&mut self, n: usize) -> usize {
        let byte = self.data.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        byte as usize % n
    }

    fn range(&mut self, lo: usize, hi_inclusive: usize) -> usize {
        lo + self.below(hi_inclusive - lo + 1)
    }

    fn chance(&mut self, num: usize, den: usize) -> bool {
        self.below(den) < num
    }

    fn pick<'b, T>(&mut self, items: &'b [T]) -> &'b T {
        &items[self.below(items.len())]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Label {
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

struct AffineProgram {
    source: String,
    label: Label,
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

struct AffineGen<'a, 'b> {
    rng: &'a mut Bytes<'b>,
    next_var: usize,
    /// Visible variables and their first-pass state (steers clean generation).
    visible: State,
    allow_uam: bool,
}

impl AffineGen<'_, '_> {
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
fn affine_program(rng: &mut Bytes) -> AffineProgram {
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


fuzz_target!(|data: &[u8]| {
    let mut bytes = Bytes { data, at: 0 };
    let program = affine_program(&mut bytes);
    let verdict = logicodex_fuzz::pipeline::check(&program.source);
    match (program.label, verdict) {
        (Label::Clean, Ok(())) => {}
        (Label::Clean, Err(error)) => {
            panic!("CLEAN program rejected: {error}\n{}", program.source)
        }
        (Label::Uam, Err(error))
            if error.contains("UseAfterMove") || error.contains("MoveFromMaybeMovedValue") => {}
        (Label::Uam, other) => {
            panic!("UAM program not rejected as use-after-move: {other:?}\n{}", program.source)
        }
    }
});
