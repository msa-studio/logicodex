#![no_main]
//! Stage B PR-25 (A25-1 Q25-10): `text_ops`.
//!
//! The fuzz bytes drive a hand-written decoder (no `arbitrary`) into a sequence of
//! `text_*` intrinsic calls on `STR[N]` locals. Oracle: no panic in lexer, parser,
//! HIR lowering or `semantic_gate`, and every program the decoder builds is
//! well typed by construction, so the gate must accept it. Lexer ->
//! `semantic_gate` only, in-process; the runtime behaviour (capacity guards,
//! runtime failure ids) is covered by `tests/property_text.rs`.

use libfuzzer_sys::fuzz_target;
use std::fmt::Write as _;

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

    fn pick<'b, T>(&mut self, items: &'b [T]) -> &'b T {
        &items[self.below(items.len())]
    }
}

const SRC_TEXTS: [&str; 6] = ["", "a", "hello", "h\u{e9}llo", "ab\u{20ac}", "xyz"];
const LITERALS: [&str; 5] = ["", "a", "bc", "\u{e9}", "xyz"];
const INTEGERS: [&str; 6] = ["0", "7", "-5", "123456", "9223372036854775807", "-9223372036854775807 - 1"];
const BYTES: [&str; 8] = ["0", "65", "90", "127", "128", "255", "256", "-1"];

fn program(bytes: &mut Bytes) -> String {
    let cap = *bytes.pick(&[8usize, 16, 24, 32]);
    let src = *bytes.pick(&SRC_TEXTS);
    let mut code = String::new();
    let _ = writeln!(code, "    let s: STR[16] = \"{src}\";");
    let _ = writeln!(code, "    let d: STR[{cap}] = \"\";");
    let mut reads = 0;
    for _ in 0..1 + bytes.below(12) {
        match bytes.below(9) {
            0 => {
                let _ = writeln!(code, "    text_append(d, \"{}\");", bytes.pick(&LITERALS));
            }
            1 => {
                let _ = writeln!(code, "    text_append_i64(d, {});", bytes.pick(&INTEGERS));
            }
            2 => {
                let _ = writeln!(code, "    text_push_byte(d, {});", bytes.pick(&BYTES));
            }
            3 => code.push_str("    text_copy(d, s);\n"),
            4 => {
                let a = bytes.below(8);
                let b = bytes.below(8);
                let _ = writeln!(code, "    text_slice(d, s, {a}, {b});");
            }
            5 => code.push_str("    text_clear(d);\n"),
            6 => code.push_str("    text_append(d, s);\n"),
            7 => {
                let at = bytes.below(40);
                let _ = writeln!(code, "    let b{reads}: I64 = text_byte_at(d, {at});");
                reads += 1;
            }
            _ => code.push_str("    print(d);\n    print(text_len(d));\n    print(text_scalar_count(d));\n"),
        }
    }
    format!("function main() -> I64 begin\n{code}    return 0;\nend\n")
}

fuzz_target!(|data: &[u8]| {
    let source = program(&mut Bytes { data, at: 0 });
    if let Err(error) = logicodex_fuzz::pipeline::check(&source) {
        panic!("well-typed text program rejected: {error}\n{source}");
    }
});
