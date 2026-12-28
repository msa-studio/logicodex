# Logicodex Handbook

**Current language tour · verified syntax · v0.46.x**

This is the current user-facing language guide. `README.md` is the project
front door and `docs/CAPABILITY_MATRIX.md` records feature maturity. Historical
architecture and design books are not language authority.

## 1. Installation and the check command

Build the compiler with the pinned toolchain, then check a program before
compiling it:

```bash
cargo build --locked
logicodex check program.ldx
```

A successful `check` validates parsing, lowering and semantic gates without
linking a native executable. Use `logicodex compile program.ldx` when you want
to build and run a native program.

## 2. Names, types, `let` and `const`

Names use lower case by convention. Types include `I64`, `I32`, `U64`, `F32`,
`F64`, `BOOL`, `STR[N]`, fixed arrays `[T; N]`, structs, enums, `Option<T>` and
`Result<T, E>`.

```ldx
let count: I64 = 3;
const LIMIT: I64 = 10;
let ready: BOOL = count < LIMIT;
let label: STR[16] = "ok";
```

```ldx
BINA kira: I64 = 3;
TETAP HAD: I64 = 10;
BINA siap: BOOL = kira < HAD;
BINA label: STR[16] = "ok";
```

`let` is a local binding. A binding is read-only by default; `let mut` is
available where mutation is required. `const` declarations are compile-time
constants and require a semicolon.

## 3. Functions and parameter modes

Functions declare parameter types and a return type. Ordinary parameters are
read-only views. `INOUT` permits a caller-visible mutation; `SINK` consumes a
value according to the ownership rules.

```ldx
function add(a: I64, b: I64) -> I64 begin
    return a + b;
end
function bump(INOUT x: I64) -> I64 begin
    x += 1;
    return x;
end
```

```ldx
FUNGSI tambah(a: I64, b: I64) -> I64 MULA
    PULANG a + b;
TAMAT
FUNGSI naik(INOUT x: I64) -> I64 MULA
    x += 1;
    PULANG x;
TAMAT
```

## 4. Control flow, `for`, and `match`

Blocks use `begin ... end` or Malay `MULA ... TAMAT`. A line ending can end a
statement; `import`, `const` and `extern` still require `;`.

```ldx
let sum: I64 = 0;
for i in 1..4 begin
    sum += i;
end
if sum == 6 begin
    print sum;
end else begin
    print 0;
end
```

```ldx
BINA jumlah: I64 = 0;
UNTUK i DALAM 1..4 MULA
    jumlah += i;
TAMAT
JIKA jumlah == 6 MULA
    PAPAR jumlah;
TAMAT
```

`match` must be exhaustive. `_` is the catch-all arm and must be last.

```ldx
enum State begin
    Ready;
    Busy;
end
function code(s: State) -> I64 begin
    match s begin
        State::Ready => begin return 1; end,
        State::Busy => begin return 2; end
    end
end
```

```ldx
PILIHAN Keadaan MULA
    Sedia;
    Sibuk;
TAMAT
FUNGSI kod(s: Keadaan) -> I64 MULA
    PADAN s MULA
        Keadaan::Sedia => MULA PULANG 1; TAMAT,
        Keadaan::Sibuk => MULA PULANG 2; TAMAT
    TAMAT
TAMAT
```

## 5. Structs and enums with values

Struct fields are named. Enum variants may carry typed values and are unpacked
by `match`.

```ldx
struct Point begin
    x: I64;
    y: I64;
end
enum Shape begin
    Square(I64);
    Rect(I64, I64);
end
```

```ldx
BENTUK Titik MULA
    x: I64;
    y: I64;
TAMAT
PILIHAN Bentuk MULA
    Petak(I64);
    Segi(I64, I64);
TAMAT
```

## 6. `Option`, `Result`, and `?`

`Option<T>` represents `Some(value)` or `None`. `Result<T, E>` represents
success with `Ok(value)` or failure with `Err(error)`. The `?` operator returns
an error from the enclosing function.

```ldx
enum Shape begin
    Square(I64);
    Rect(I64, I64);
end
function area(s: Shape) -> Result<I64, IoError> begin
    match s begin
        Shape::Square(a) => begin return Ok(a * a); end,
        Shape::Rect(a, b) => begin
            if a == 0 begin return Err(IoError::Other); end
            return Ok(a * b);
        end
    end
end
function total() -> Result<I64, IoError> begin
    return Ok(area(Shape::Rect(2, 3))?);
end
```

```ldx
PILIHAN Bentuk MULA
    Petak(I64);
    Segi(I64, I64);
TAMAT
FUNGSI luas(s: Bentuk) -> Result<I64, IoError> MULA
    PADAN s MULA
        Bentuk::Petak(a) => MULA PULANG JADI(a * a); TAMAT,
        Bentuk::Segi(a, b) => MULA
            JIKA a == 0 MULA PULANG RALAT(IoError::Other); TAMAT
            PULANG JADI(a * b);
        TAMAT
    TAMAT
TAMAT
FUNGSI jumlah() -> Result<I64, IoError> MULA
    PULANG JADI(luas(Bentuk::Segi(2, 3))?);
TAMAT
```

## 7. Generics and function references

Generic types and functions use angle brackets. A function reference has type
`FN(parameters) -> return` and can be passed to another function.

```ldx
function twice(x: I64) -> I64 begin
    return x * 2;
end
function apply(f: FN(I64) -> I64, x: I64) -> I64 begin
    return f(x);
end
let answer: I64 = apply(twice, 21);
```

```ldx
FUNGSI ganda(x: I64) -> I64 MULA
    PULANG x * 2;
TAMAT
FUNGSI guna(f: FUNGSI(I64) -> I64, x: I64) -> I64 MULA
    PULANG f(x);
TAMAT
BINA jawapan: I64 = guna(ganda, 21);
```

## 8. Arrays and bounded strings

Fixed arrays carry their length in the type. Index reads and writes are checked
by the normal semantic rules. Text values use an explicit fixed capacity such as
`STR[16]`; an unbounded `STR` is not a current value type.

```ldx
let xs: [I64; 3] = [10, 20, 30];
let first: I64 = xs[0];
xs[1] = 21;
let name: STR[16] = "Ady";
```

```ldx
BINA xs: [I64; 3] = [10, 20, 30];
BINA pertama: I64 = xs[0];
xs[1] = 21;
BINA nama: STR[16] = "Ady";
```

## 9. Modules

An `import` declaration must end with `;`. Public functions can be called
through the module name.

```ldx
import math;
print math.add(2, 3);
```

```ldx
import matematik;
PAPAR matematik.tambah(2, 3);
```

The module example is a syntax illustration; a real imported module must be
present beside the root file and export the referenced function.

## 10. Actors and capabilities

`spawn` and `join` execute under the actor profile. Use
`logicodex compile --profile actor program.ldx`; the bounded actor and channel
scope is documented in `docs/CAPABILITY_MATRIX.md`. The default `check`
profile reports the capability requirement instead of silently enabling a
runtime feature.

## 11. Casts and operators

Casts use `as`. Integer xor is `^`; arithmetic and comparisons require compatible
operand types.

```ldx
let bits: I64 = 5 ^ 1;
let n: I64 = 3;
let wide: F64 = n as F64;
```

```ldx
BINA bit: I64 = 5 ^ 1;
BINA n: I64 = 3;
BINA lebar: F64 = n SEBAGAI F64;
```

## 12. Reading an error

Diagnostics carry a stable `LDX-` code, a source position, and a message. Use
the code when searching the repository or reporting a defect; do not rely on
wording alone.

For example, assigning an integer where an enum is required is rejected with
`LDX-0030`:

<!-- doc-test: error LDX-0030 -->
```ldx
enum E begin A; end
let value: I64 = E::A;
```

## 13. Practical workflow

1. Start from `README.md` and this handbook.
2. Put a small program in a `.ldx` file.
3. Run `logicodex check file.ldx`.
4. Fix the reported `LDX-` code and position.
5. Compile only after checking succeeds.

Every positive `ldx` block in this handbook, the README, and
`examples/README.md` is exercised by the documentation example test. A block
marked `<!-- doc-test: error LDX-xxxx -->` is an intentional negative case and
must state the expected code.
