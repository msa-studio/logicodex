//! Card O1, class "Calls": a narrow integer argument of an `extern` function
//! arrives with its value, also when the C code was made by Clang, which reads
//! the argument as a 32-bit register.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const C: &str = "#include <stdbool.h>
long t_i8(signed char x) { return x; }
long t_i16(short x) { return x; }
long t_u8(unsigned char x) { return x; }
long t_u16(unsigned short x) { return x; }
long t_bool(bool x) { return x + 10; }
long t_i32(int x) { return x; }
long t_many(long a, signed char b, long c, unsigned char d, long e, long f, short g, bool h)
{ return a + b * 2L + c + d * 3L + e + f + g * 5L + h; }
signed char r_i8(long x) { return (signed char)x; }
unsigned short r_u16(long x) { return (unsigned short)x; }
bool r_bool(long x) { return x > 5; }
";

const LDX: &str = "extern function t_i8(x: I8) -> I64;
extern function t_i16(x: I16) -> I64;
extern function t_u8(x: U8) -> I64;
extern function t_u16(x: U16) -> I64;
extern function t_bool(x: BOOL) -> I64;
extern function t_i32(x: I32) -> I64;
extern function t_many(a: I64, b: I8, c: I64, d: U8, e: I64, f: I64, g: I16, h: BOOL) -> I64;
extern function r_i8(x: I64) -> I8;
extern function r_u16(x: I64) -> U16;
extern function r_bool(x: I64) -> BOOL;
function id(x: I64) -> I64 begin
    return x;
end
function main() -> I64 begin
    let w = id(1000);
    let v = id(0 - 70000);
    let s: I8 = 100i8;
    unsafe begin
        print(t_i8(s + s));
        print(t_i8(w as I8));
        print(t_i16(v as I16));
        print(t_u8(w as U8));
        print(t_u16(v as U16));
        print(t_bool(w > 5));
        print(t_i32((w * 10000000) as I32));
        print(t_many(1, w as I8, 1, w as U8, 1, 1, v as I16, w > 5));
        print(r_i8(w));
        print(r_u16(v));
        print(r_bool(w));
    end;
    return 0;
end
";

fn run(command: &mut Command) -> String {
    let output = command.output().expect("start command");
    assert!(output.status.success(), "{command:?}: {output:?}");
    String::from_utf8(output.stdout).expect("UTF-8 output")
}

fn expected() -> String {
    let (w, v) = (1000_i64, -70000_i64);
    let many = 4 + (w as i8 as i64) * 2 + (w as u8 as i64) * 3 + (v as i16 as i64) * 5 + 1;
    let lines = [
        -56,
        w as i8 as i64,
        v as i16 as i64,
        w as u8 as i64,
        v as u16 as i64,
        11,
        (w * 10_000_000) as i32 as i64,
        many,
        w as i8 as i64,
        v as u16 as i64,
    ];
    let lines: Vec<_> = lines.iter().map(i64::to_string).collect();
    format!("{}\n1\n", lines.join("\n"))
}

fn check(name: &str, c_compiler: &Path) {
    let dir = std::env::temp_dir().join(format!("ldx_o1_ffi_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    std::fs::write(dir.join("t.c"), C).expect("write C");
    std::fs::write(dir.join("p.ldx"), LDX).expect("write source");
    let names = C.lines().filter(|line| line.contains('(')).map(|line| {
        let name = line.split('(').next().expect("name");
        format!("\"{}\"", name.rsplit(' ').next().expect("name"))
    });
    let names: Vec<_> = names.filter(|name| name.contains('_')).collect();
    let manifest = format!(
        "[dependencies.c.t]\nlink = \"o1t\"\nallow = [{}]\n",
        names.join(", ")
    );
    std::fs::write(dir.join("logicodex.toml"), manifest).expect("write manifest");
    let at = |program: &Path| {
        let mut command = Command::new(program);
        command.current_dir(&dir).env("LIBRARY_PATH", &dir);
        command
    };
    run(at(c_compiler).args(["-O2", "-fPIC", "-c", "t.c", "-o", "t.o"]));
    run(at(Path::new("ar")).args(["rcs", "libo1t.a", "t.o"]));
    let compiler = Path::new(env!("CARGO_BIN_EXE_logicodex"));
    run(at(compiler).args(["compile", "p.ldx", "-o", "p"]));
    let printed = run(&mut at(&dir.join("p")));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(printed, expected(), "{name}");
}

#[test]
fn narrow_arguments_reach_c_code_of_the_system_compiler() {
    check("cc", Path::new("cc"));
}

#[test]
fn narrow_arguments_reach_c_code_of_the_pinned_clang() {
    let prefix = std::env::var("LLVM_SYS_231_PREFIX").expect("LLVM_SYS_231_PREFIX is set");
    check("clang", &PathBuf::from(prefix).join("bin/clang"));
}

/// C can return a number that is no variant, so an enum is no result type.
#[test]
fn an_extern_result_is_not_an_enum() {
    let dir = std::env::temp_dir().join(format!("ldx_o1_ffi_enum_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create test folder");
    let check = |signature: &str| {
        let source = format!("enum E begin A; B; end\nextern function ext{signature};\n");
        std::fs::write(dir.join("p.ldx"), source).expect("write source");
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["check", "p.ldx"])
            .current_dir(&dir)
            .output()
            .expect("run compiler");
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.success(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    };
    let (ok, text) = check("(x: I64) -> E");
    assert!(!ok && text.contains("code: LDX-0063"), "{text}");
    assert!(text.contains("`ext`") && text.contains("type E"), "{text}");
    let (ok, text) = check("(e: E) -> I64");
    assert!(ok, "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
