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
linking a native executable. `logicodex compile program.ldx -o program` builds a
native executable; run it with `./program`.

### Quiet output, times and profiles

While you edit, use `check`: it is much faster than `compile`. Three options help:

| Option | Commands | Meaning |
|---|---|---|
| `-q`, `--quiet` | `compile`, `check` | No status lines. Errors, warnings, files and exit codes stay as they are |
| `--timings` | `compile`, `check` | The time of each step, on the error output, also after a failure |
| `--profile NAME` | `check` | Also refuse what `compile --profile NAME` refuses because of the profile, such as actors without `--profile actor` |

Without `--profile`, `check` does not look at the profile. With it, `check` still does
not try to generate code or to link. `compile --secure` writes a plan only; it does no
integrity check.

Semasa menyunting, gunakan `check` kerana ia jauh lebih cepat daripada `compile`.
`--quiet` menyembunyikan baris status, tetapi ralat dan amaran kekal. `--timings`
menunjukkan masa setiap langkah. `check --profile NAMA` turut menolak perkara yang
ditolak oleh `compile` kerana profil itu.

Messages are in English. Use `--lang ms` or `LOGICODEX_LANG=ms` for Malay, and
`--lang both` for both.

Every form has an English and a Malay spelling, and both give the same program.
Malay keywords are written in upper case.

## 2. Names, types, `let` and `const`

Types are the integers `I8` to `I64` and `U8` to `U64`, `F32`, `F64`, `Bool`, text
`STR[N]`, fixed arrays `[T; N]`, structs, enums, `Option<T>`, `Result<T, E>` and
function references `FN(...)`. An integer literal is an `I64` unless its place or a
suffix says otherwise (`7u8`); a decimal literal is an `F64` (`1.5f32` is an `F32`).
`0x1F`, `1_000` and `'a'` (a `U8`) are integer literals too.

```ldx
let count: I64 = 3;
const LIMIT: I64 = 10;
let ready: Bool = count < LIMIT;
let label: STR[16] = "ok";
```

```ldx
BINA kira: I64 = 3;
TETAP HAD: I64 = 10;
BINA siap: Bool = kira < HAD;
BINA label: STR[16] = "ok";
```

`let` declares a variable, and it can be changed later: `count = 4` or `count += 1`.
There is no `let mut`. `const` declares a compile-time constant at the top level of
a file; its line ends with `;`.

### User dictionaries (`--dict`)

`--dict PATH` adds your own words to the language. For example, `words.json` adds
`kalau` as another word for `IF`:

```json
{"tokens": {"IF": {"expert": "IF", "primary_ms": "JIKA", "aliases": ["kalau"]}}}
```

Then `logicodex compile program.ldx --dict words.json` accepts this program:

```text
kalau true begin
    print 1;
end
```

A dictionary only adds. It cannot change, hide or remove a word that the language
has. These entries are refused before the program is read as Logicodex:

| Entry | Reason |
|---|---|
| `LET` with `if`, or `PLUS` with `-` | The spelling already has another meaning |
| `text_clear` with `text_len` | The spelling is the name of another function |
| `IF` with an empty text, `ka lau` or `9x` | It is not a word. A word begins with a letter `A` to `Z`, `a` to `z` or `_`, then has only these and digits |
| `PLUS` with `@` | A dictionary cannot add a symbol |
| A name with the `canonical` name `nama_baru` | The language has no such name |
| One spelling for two meanings, or the same key twice | The meaning would depend on the order |

All problems of a dictionary are reported together. Earlier versions let a
dictionary replace a built-in word; such a dictionary now needs another spelling.

**Bahasa Melayu.** `--dict PATH` menambah perkataan anda sendiri, seperti `kalau`
untuk `IF` dalam contoh di atas. Kamus hanya menambah; ia tidak boleh mengubah,
menyembunyikan atau membuang perkataan yang sudah ada. Semua masalah dalam kamus
dilaporkan sekali gus.

## 3. Functions and parameter modes

| Mode | Malay | Meaning |
|---|---|---|
| none | none | The function reads its own copy and cannot change it (`LDX-0199`). Copy it into a `let` to change it |
| `INOUT` | `UBAH` | The function changes the caller's variable. The argument is a whole variable; the call has no extra mark |
| `SINK` | `AMBIL` | The function takes over the value. Owned text cannot be used by the caller afterwards |

### Read-only array views (`[]T`)

A parameter such as `xs: []I64` is a read-only view of the caller's array. It does
not copy or allocate the elements. The function can receive a whole array, a
struct field or an array element; the view only reads the caller's storage.
`array_len(xs)` returns its run-time length, and every `xs[i]` index is checked
against that length. A view cannot be stored in a local or returned from a
function. Use `INOUT`/`UBAH` when the function must change the caller's value.

<!-- doc-test: output 6 -->
```ldx
// English: the view reads two elements and reports their sum.
function total(xs: []I64) -> I64 begin
    return xs[0] + xs[1];
end
let samples: [I64; 2] = [2, 4];
print total(samples);
```

<!-- doc-test: output 6 -->
```ldx
FUNGSI jumlah(xs: []I64) -> I64 MULA
    PULANG xs[0] + xs[1];
TAMAT
BINA sampel: [I64; 2] = [2, 4];
PAPAR jumlah(sampel);
```

Dalam Bahasa Melayu, parameter seperti `xs: []I64` ialah paparan baca sahaja
kepada tatasusunan pemanggil. Elemen tidak disalin atau diperuntukkan. Fungsi
boleh menerima seluruh tatasusunan, medan struct atau elemen tatasusunan; ia
hanya membaca storan pemanggil. `array_len(xs)` memulangkan panjang masa jalan,
dan setiap indeks `xs[i]` diperiksa terhadap panjang itu. Paparan tidak boleh
disimpan dalam pemboleh ubah tempatan atau dipulangkan oleh fungsi. Gunakan
`UBAH`/`INOUT` apabila fungsi perlu mengubah nilai pemanggil.

### Read-only text views (`STR[]`)

A parameter `t: STR[]` (`TEKS[]` is the same) reads a caller's text of any
capacity without copying it. The argument is a whole text: a local, a parameter,
a struct field, a field of an array element or a text literal. A call result
must be stored in a `let` first. Every built-in that only reads a text accepts
the view; a built-in that writes a text rejects it (`LDX-0235`). The length is
read when the call starts, after all arguments have run. To write, use
`UBAH STR[]` (below).

<!-- doc-test: output 5 -->
```ldx
function size(t: STR[]) -> I64 begin
    return text_len(t);
end
let name: STR[16] = "abc";
print size(name) + size("de");
```

<!-- doc-test: output 5 -->
```ldx
FUNGSI panjang(t: TEKS[]) -> I64 MULA
    PULANG text_len(t);
TAMAT
BINA nama: TEKS[16] = "abc";
PAPAR panjang(nama) + panjang("de");
```

Dalam Bahasa Melayu, parameter `t: TEKS[]` membaca teks pemanggil pada apa-apa
kapasiti tanpa menyalinnya. Argumennya ialah seluruh teks: pemboleh ubah
tempatan, parameter, medan struct, medan bagi elemen tatasusunan atau literal
teks. Hasil panggilan mesti disimpan dalam `BINA` dahulu. Fungsi terbina dalam
yang menulis teks menolak paparan ini (`LDX-0235`). Untuk menulis, gunakan
`UBAH TEKS[]` (di bawah).

### Parts of arrays and text (`a[x..<y]`)

`a[x..<y]` passes the elements from `x` up to, not including, `y` to a `[]T`
parameter, and `a[x..=y]` also passes `y`. `t[x..<y]` passes the bytes of a text to a `STR[]` parameter or to a
built-in that only reads a text. Nothing is copied. Both bounds are required
`I64` values with `0 <= x <= y <= length`; `x..<x` is empty. With `..=`, `y` must be
below the length, and the part has at least one element. All arguments and
bounds run from left to right first, then the ranges are checked and the call
starts. A part outside an array stops with error 1001, outside a text with 1003,
and a text bound inside a character with 1004. A constant range outside a fixed
array is rejected at compile time (`LDX-0238`). A part is only an argument: it
cannot be stored, returned or written (`LDX-0237`, `LDX-0235`). Take a part of
a part through a view parameter; `a[1..<5][0..<2]` is rejected.

<!-- doc-test: output 7 bc -->
```ldx
function total(xs: []I64) -> I64 begin
    let sum: I64 = 0;
    for i in 0..<array_len(xs) begin sum += xs[i]; end
    return sum;
end
function show(t: STR[]) begin
    print t;
end
let samples: [I64; 4] = [1, 3, 4, 9];
let name: STR[16] = "abcd";
print total(samples[1..<3]);
show(name[1..<3]);
```

<!-- doc-test: output 7 bc -->
```ldx
FUNGSI jumlah(xs: []I64) -> I64 MULA
    BINA hasil: I64 = 0;
    UNTUK i DALAM 0..<array_len(xs) MULA hasil += xs[i]; TAMAT
    PULANG hasil;
TAMAT
FUNGSI tunjuk(t: TEKS[]) MULA
    PAPAR t;
TAMAT
BINA sampel: [I64; 4] = [1, 3, 4, 9];
BINA nama: TEKS[16] = "abcd";
PAPAR jumlah(sampel[1..<3]);
tunjuk(nama[1..<3]);
```

Dalam Bahasa Melayu, `a[x..<y]` menghantar elemen dari `x` hingga sebelum `y`
kepada parameter `[]T`, dan `a[x..=y]` menghantar `y` sekali. `t[x..<y]` menghantar bait teks kepada parameter
`TEKS[]` atau fungsi terbina dalam yang hanya membaca teks. Tiada salinan
dibuat. Kedua-dua had wajib berjenis `I64` dengan `0 <= x <= y <= panjang`.
Dengan `..=`, `y` mesti kurang daripada panjang.
Semua argumen dan had dinilai dari kiri ke kanan dahulu, kemudian julat
diperiksa dan panggilan bermula. Julat di luar tatasusunan berhenti dengan
ralat 1001, di luar teks dengan 1003, dan had di tengah aksara dengan 1004.
Julat pemalar di luar tatasusunan tetap ditolak semasa kompil (`LDX-0238`).
Bahagian hanyalah argumen: ia tidak boleh disimpan, dipulangkan atau ditulis
(`LDX-0237`, `LDX-0235`). Ambil bahagian daripada bahagian melalui parameter
paparan; `a[1..<5][0..<2]` ditolak.

### Writable array views (`UBAH []T` / `INOUT []T`)

`INOUT xs: []T` (Malay `UBAH xs: []T`) is a writable view of the caller's
array. It can receive a whole writable local, a struct field, an array element,
or a checked part such as `a[1..<3]`; a `UBAH []T` parameter can be passed on,
whole or as a part. Writes through `xs[i]`, compound assignments, `replace` and
`swap` update the caller's storage. Every index is checked against the view's
run-time length (array failure 1001). The root must be writable: read-only
parameters, read views, call results and overlapping arguments are rejected
(`LDX-0199`, `LDX-0235`, `LDX-0234` and `LDX-0074`). The view itself cannot be
replaced: `xs = ys` is `LDX-0239`. A fixed `INOUT [T; N]`
parameter still requires a whole local. Stored or returned views and `SINK []T`
remain unavailable.

<!-- doc-test: output 1 9 3 -->
```ldx
function set_middle(INOUT xs: []I64) begin
    xs[0] = 9;
end
let values: [I64; 3] = [1, 2, 3];
set_middle(values[1..<2]);
print values[0];
print values[1];
print values[2];
```

`UBAH xs: []T` (Bahasa Inggeris: `INOUT xs: []T`) ialah paparan boleh tulis
kepada tatasusunan pemanggil. Ia boleh menerima pemboleh ubah tempatan yang
boleh ditulis, medan struct, elemen tatasusunan atau bahagian yang diperiksa
seperti `a[1..<3]`; parameter `UBAH []T` juga boleh diteruskan seluruhnya atau
sebagai bahagian. Tugasan melalui `xs[i]`, tugasan gabungan, `replace` dan
`swap` mengubah storan pemanggil. Setiap indeks diperiksa terhadap panjang masa
jalan paparan (ralat tatasusunan 1001). Akar mesti boleh ditulis: parameter baca
sahaja, paparan baca, hasil panggilan dan argumen bertindih ditolak
(`LDX-0199`, `LDX-0235`, `LDX-0234` dan `LDX-0074`). Paparan itu sendiri tidak
boleh diganti: `xs = ys` ialah `LDX-0239`. Parameter tetap
`INOUT [T; N]` masih memerlukan seluruh pemboleh ubah tempatan. Paparan yang
disimpan atau dipulangkan, dan `SINK []T` masih belum tersedia.

<!-- doc-test: output 1 9 3 -->
```ldx
FUNGSI tetapkan_tengah(UBAH xs: []I64) MULA
    xs[0] = 9;
TAMAT
BINA nilai: [I64; 3] = [1, 2, 3];
tetapkan_tengah(nilai[1..<2]);
PAPAR nilai[0];
PAPAR nilai[1];
PAPAR nilai[2];
```

### Writable text views (`UBAH STR[]` / `INOUT STR[]`)

`INOUT t: STR[]` (Malay `UBAH t: TEKS[]`) writes text into the caller's
storage, up to the caller's capacity. It can receive a whole writable local, a
struct field, a text field of an array element, an `INOUT STR[N]` parameter or
a writable view parameter. Every built-in that writes a text accepts it and
fails as it does for `STR[N]`; the capacity is checked at run time. It can be
passed on as `UBAH STR[]`, or as `STR[]`, whole or as a part.

A part cannot be written (`LDX-0240`). The view cannot be assigned, swapped or
replaced as a whole (`LDX-0241`); use `text_copy`. Literals and call results
(`LDX-0234`), read-only parameters, `STR[]` views (`LDX-0235`) and overlapping
arguments of one root (`LDX-0074`) are rejected. `INOUT STR[N]` still needs a
whole local, and a built-in cannot write a field directly (`LDX-0075`).

<!-- doc-test: output usr/lib -->
```ldx
function path(INOUT out: STR[], dir: STR[], name: STR[]) -> I64 begin
    text_copy(out, dir);
    text_append(out, "/");
    text_append(out, name);
    return text_len(out);
end
let p: STR[32] = "";
let n: I64 = path(p, "usr", "lib");
print p;
```

<!-- doc-test: output usr/lib -->
```ldx
FUNGSI laluan(UBAH keluar: TEKS[], folder: TEKS[], nama: TEKS[]) -> I64 MULA
    teks_salin(keluar, folder);
    teks_tambah(keluar, "/");
    teks_tambah(keluar, nama);
    PULANG teks_panjang(keluar);
TAMAT
BINA p: TEKS[32] = "";
BINA n: I64 = laluan(p, "usr", "lib");
PAPAR p;
```

Dalam Bahasa Melayu, `UBAH t: TEKS[]` menulis teks ke dalam storan pemanggil,
sehingga kapasiti pemanggil. Ia menerima pemboleh ubah tempatan yang boleh
ditulis, medan struct, medan teks bagi elemen tatasusunan, parameter
`UBAH TEKS[N]` atau parameter paparan boleh tulis. Setiap fungsi terbina dalam
yang menulis teks menerimanya dan gagal sama seperti bagi `TEKS[N]`; kapasiti
diperiksa semasa program berjalan. Ia boleh diteruskan sebagai `UBAH TEKS[]`,
atau sebagai `TEKS[]`, seluruhnya atau sebahagian. Bahagian teks tidak boleh
ditulis (`LDX-0240`). Paparan itu tidak boleh diberi nilai, ditukar atau
diganti seluruhnya (`LDX-0241`); gunakan `teks_salin`. Literal dan hasil
panggilan (`LDX-0234`), parameter baca sahaja, paparan `TEKS[]` (`LDX-0235`)
dan argumen bertindih bagi satu akar (`LDX-0074`) ditolak. `UBAH TEKS[N]` masih
memerlukan seluruh pemboleh ubah tempatan, dan fungsi terbina dalam tidak boleh
menulis medan secara terus (`LDX-0075`).

<!-- doc-test: output 6 -->
```ldx
function add(a: I64, b: I64) -> I64 begin
    return a + b;
end
function bump(INOUT x: I64) begin
    x += 1;
end
let n: I64 = add(2, 3);
bump(n);
print n;
```

<!-- doc-test: output 6 -->
```ldx
FUNGSI tambah(a: I64, b: I64) -> I64 MULA
    PULANG a + b;
TAMAT
FUNGSI naik(UBAH x: I64) MULA
    x += 1;
TAMAT
BINA n: I64 = tambah(2, 3);
naik(n);
PAPAR n;
```

## 4. Control flow, `for`, and `match`

Blocks use `begin ... end` or Malay `MULA ... TAMAT`. A line ending can end a
statement; `import`, `const` and `extern` still require `;`. A statement goes on over
a line ending only inside `(` or `[`.

A range says where it ends:

| Range | Last value | `1` and `4` give |
|---|---|---|
| `a..<b` | before `b` | 1, 2, 3 |
| `a..=b` | `b` | 1, 2, 3, 4 |

`for i in a..<b` counts up through the range, and `i` is read-only. A range whose
start lies behind its end runs zero times. Use `..<` with a length, as in
`0..<array_len(xs)`, and `..=` for a count that people say, as in `1..=10`. The old
spelling `a..b` meant `a..<b`; it is now an error (`LDX-0249`) that names both.

Dalam Bahasa Melayu: `a..<b` berhenti sebelum `b`, dan `a..=b` memasukkan `b`. Ejaan
lama `a..b` bermaksud `a..<b`; kini ia ralat yang menamakan kedua-dua pilihan.

`while` and `loop`
also exist, with `break` and `continue`. `else if` needs no extra block.

<!-- doc-test: output 6 -->
```ldx
let sum: I64 = 0;
for i in 1..<4 begin
    sum += i;
end
if sum == 6 begin
    print sum;
end else begin
    print 0;
end
```

<!-- doc-test: output 6 -->
```ldx
BINA jumlah: I64 = 0;
UNTUK i DALAM 1..<4 MULA
    jumlah += i;
TAMAT
JIKA jumlah == 6 MULA
    PAPAR jumlah;
TAMAT MELAINKAN MULA
    PAPAR 0;
TAMAT
```

<!-- doc-test: output 10 -->
```ldx
let sum: I64 = 0;
for i in 1..=4 begin sum += i; end
print sum;
```

`match` must cover every variant of an enum. A `match` on a number, a `Bool` or text
needs a `_` arm. `_` is the last arm. Arms are separated by commas.

<!-- doc-test: output 2 -->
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
print code(State::Busy);
```

<!-- doc-test: output 2 -->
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
PAPAR kod(Keadaan::Sibuk);
```

## 5. Structs and enums with values

A struct value is built with its fields in order. An enum variant may carry values,
and `match` takes them out. An enum is its own type: write `e as I64` when you need
the number of a variant without values. A number never becomes an enum.

<!-- doc-test: output 9 6 -->
```ldx
struct Point begin
    x: I64;
    y: I64;
end
let p: Point = Point(3, 4);
p.x = 5;
print p.x + p.y;
enum Shape begin
    Square(I64);
    Rect(I64, I64);
end
let s: Shape = Shape::Rect(2, 3);
match s begin
    Shape::Square(a) => begin print a * a; end,
    Shape::Rect(a, b) => begin print a * b; end
end
```

<!-- doc-test: output 9 6 -->
```ldx
BENTUK Titik MULA
    x: I64;
    y: I64;
TAMAT
BINA p: Titik = Titik(3, 4);
p.x = 5;
PAPAR p.x + p.y;
PILIHAN Bentuk MULA
    Petak(I64);
    Segi(I64, I64);
TAMAT
BINA s: Bentuk = Bentuk::Segi(2, 3);
PADAN s MULA
    Bentuk::Petak(a) => MULA PAPAR a * a; TAMAT,
    Bentuk::Segi(a, b) => MULA PAPAR a * b; TAMAT
TAMAT
```

## 6. `Option`, `Result`, and `?`

`Option<T>` represents `Some(value)` or `None`. `Result<T, E>` represents
success with `Ok(value)` or failure with `Err(error)`. In Malay they are `ADA`,
`TIADA`, `JADI` and `RALAT`. `e?` gives the success value, or returns the failure from
the function at once. The function must return the same kind, and for `Result` the
same error type.

<!-- doc-test: output 7 -->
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
    return Ok(area(Shape::Rect(2, 3))? + 1);
end
match total() begin
    Ok(v) => begin print v; end,
    Err(e) => begin print e as I64; end
end
```

<!-- doc-test: output 7 -->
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
    PULANG JADI(luas(Bentuk::Segi(2, 3))? + 1);
TAMAT
PADAN jumlah() MULA
    JADI(v) => MULA PAPAR v; TAMAT,
    RALAT(e) => MULA PAPAR e SEBAGAI I64; TAMAT
TAMAT
```

## 7. Generics and function references

Functions, enums and structs can be generic. The types are found from the
arguments, or from the annotation such as `Box<I64>`. A function reference has type
`FN(parameters) -> return` and can be a parameter, a variable, a field, an array
element or a result. A reference in a field is called directly: `b.f(x)`.

<!-- doc-test: output 42 7 -->
```ldx
function twice(x: I64) -> I64 begin
    return x * 2;
end
function apply(f: FN(I64) -> I64, x: I64) -> I64 begin
    return f(x);
end
function first<T>(a: T, b: T) -> T begin
    return a;
end
print apply(twice, 21);
print first(7, 8);
```

<!-- doc-test: output 42 7 -->
```ldx
FUNGSI ganda(x: I64) -> I64 MULA
    PULANG x * 2;
TAMAT
FUNGSI guna(f: FUNGSI(I64) -> I64, x: I64) -> I64 MULA
    PULANG f(x);
TAMAT
FUNGSI pertama<T>(a: T, b: T) -> T MULA
    PULANG a;
TAMAT
PAPAR guna(ganda, 21);
PAPAR pertama(7, 8);
```

A field or element can be written through a chain such as `b.v[1] = 9`.
`replace(place, value)` (`ganti`) stores the value and returns the old one, and
`swap(a, b)` (`tukar`) exchanges two places.

<!-- doc-test: output 42 9 1 7 9 -->
```ldx
struct Box<T> begin
    v: T;
    f: FN(I64) -> I64;
end
function twice(x: I64) -> I64 begin
    return x * 2;
end
let xs: [I64; 2] = [1, 2];
let b: Box<[I64; 2]> = Box(xs, twice);
print b.f(21);
b.v[1] = 9;
let old: I64 = replace(b.v[0], 7);
print b.v[1];
print old;
swap(b.v[0], b.v[1]);
print b.v[1];
print b.v[0];
```

<!-- doc-test: output 42 9 1 7 9 -->
```ldx
BENTUK Kotak<T> MULA
    v: T;
    f: FUNGSI(I64) -> I64;
TAMAT
FUNGSI ganda(x: I64) -> I64 MULA
    PULANG x * 2;
TAMAT
BINA xs: [I64; 2] = [1, 2];
BINA k: Kotak<[I64; 2]> = Kotak(xs, ganda);
PAPAR k.f(21);
k.v[1] = 9;
BINA lama: I64 = ganti(k.v[0], 7);
PAPAR k.v[1];
PAPAR lama;
tukar(k.v[0], k.v[1]);
PAPAR k.v[1];
PAPAR k.v[0];
```

A generic function or struct can also take an integer parameter, written
`const N: I64` (Malay `TETAP N: I64`), and use it in `[T; N]` or `STR[N]`. The
argument is an integer literal or a constant, not arithmetic such as `4 + 4`, or
is found from the arguments or the annotation. Inside a function body `N` is an
`I64` value, unless a local with the same name hides it.

<!-- doc-test: output 3 Aina -->
```ldx
struct Name<const N: I64> begin
    text: STR[N];
end
function length<T, const N: I64>(a: [T; N]) -> I64 begin
    return N;
end
let xs: [I64; 3] = [1, 2, 3];
let user: Name<8> = Name("Aina");
print length(xs);
print user.text;
```

<!-- doc-test: output 3 Aina -->
```ldx
BENTUK Nama<TETAP N: I64> MULA
    teks: STR[N];
TAMAT
FUNGSI panjang<T, TETAP N: I64>(a: [T; N]) -> I64 MULA
    PULANG N;
TAMAT
BINA xs: [I64; 3] = [1, 2, 3];
BINA pengguna: Nama<8> = Nama("Aina");
PAPAR panjang(xs);
PAPAR pengguna.teks;
```

## 8. Arrays and bounded strings

A fixed array carries its length in its type, and the length may be a `const`. Every
index is checked. An array literal needs a typed `let`. `m[1][0]` can be read and
written.

Text uses a fixed capacity in bytes, such as `STR[16]`. A plain `STR` exists, but it
holds only a length, so it cannot be printed or compared (`LDX-0118`).

<!-- doc-test: output 31 Ady -->
```ldx
let xs: [I64; 3] = [10, 20, 30];
let first: I64 = xs[0];
xs[1] = 21;
let name: STR[16] = "Ady";
print first + xs[1];
print name;
```

<!-- doc-test: output 31 Ady -->
```ldx
BINA xs: [I64; 3] = [10, 20, 30];
BINA pertama: I64 = xs[0];
xs[1] = 21;
BINA nama: STR[16] = "Ady";
PAPAR pertama + xs[1];
PAPAR nama;
```

`[v; N]` fills all `N` slots with `v`. `N` is a number, a constant or an integer
parameter. `v` runs exactly once, also when `N` is 0, and each slot is its own
copy. An owned value, such as a struct that holds `STR[N]`, cannot be copied, so it
is rejected (`LDX-0021`, or `LDX-0070` inside a generic function). `None` is the
exception: `[None; N]` and `[None, None]` take their type from the annotation.

<!-- doc-test: output 7 9 0 -->
```ldx
let a: [I64; 3] = [7; 3];
a[1] = 9;
print a[0];
print a[1];
let holes: [Option<I64>; 2] = [None; 2];
let first: Option<I64> = replace(holes[0], None);
match first begin Some(v) => begin print v; end, None => begin print 0; end end
```

<!-- doc-test: output 7 9 0 -->
```ldx
BINA a: [I64; 3] = [7; 3];
a[1] = 9;
PAPAR a[0];
PAPAR a[1];
BINA kosong: [Option<I64>; 2] = [None; 2];
BINA pertama: Option<I64> = ganti(kosong[0], None);
PADAN pertama MULA Some(v) => MULA PAPAR v; TAMAT, None => MULA PAPAR 0; TAMAT TAMAT
```

## 9. Modules

`import math;` reads `math.ldx` beside the file. Use its `public` functions, structs,
enums and constants through the module name. Each file imports what it uses.

<!-- doc-test: output 5 -->
```ldx
import math;
print math.add(2, 3);
```

<!-- doc-test: output 5 -->
```ldx
import matematik;
PAPAR matematik.tambah(2, 3);
```

The module example is a syntax illustration; a real imported module must be
present beside the root file and export the referenced function.

## 10. Actors and capabilities

`spawn` starts an actor on its own thread, and `join` waits for every actor of that
name that was started. An actor gets its own copy of its arguments, which are scalars
or channels. A channel is a type of its own, not a number. If an actor cannot be
started or a channel cannot be made, the program stops with error 1008. `check` without
a profile accepts the program; to run it, compile with
`logicodex compile --profile actor program.ldx -o program`. Without that profile,
`compile` stops with an error. `docs/CAPABILITY_MATRIX.md` has the scope of actors
and channels.

<!-- doc-test: output 5 -->
```ldx
actor worker(n: I64) begin
    print n;
end
spawn worker(5);
join worker;
```

Reading or writing a file needs a grant when you compile, such as
`--grant storage.read`. C functions need an explicit permission as well.

## 11. Casts and operators

Casts use `as`. Arithmetic and comparisons require compatible operand types.

| Meaning | Words | Sign |
|---|---|---|
| Logical and | `and`, `AND`, `dan`, `DAN` | `&&` |
| Logical or | `or`, `OR`, `atau`, `ATAU` | `\|\|` |
| Logical not | `not`, `NOT`, `bukan`, `BUKAN` | `!` |
| Bitwise xor | `xor`, `XOR`, `bit_xor`, `BIT_XOR`, `XOR_BIT` | none |

A word has exactly the meaning and the strength of its sign. So `not` binds to the
value directly behind it, as `!` does: `not a == b` is read as `(not a) == b`. With
numbers that is a type error; write `not (a == b)` or `a != b`. `xor` works on
integers, binds tighter than `|` and looser than `&`, and has no short form: write
`x = x xor y`. For two `Bool` values, `a != b` is the exclusive or.

Earlier versions wrote `^`, which many people read as a power. It is now an error that
names `xor` (`LDX-0250`, `LDX-0251`). When the place on the left calls a function, take
its value once: `let i: I64 = next(); a[i] = a[i] xor y;`.

These words cannot be names (`LDX-0252`).

The Malay name of `text_push_byte` is `teks_tambah_bait`; `teks_tolak_bait` also works.

Dalam Bahasa Melayu: perkataan mempunyai maksud dan kekuatan yang sama seperti
tandanya. `bukan a == b` dibaca sebagai `(bukan a) == b`; untuk nombor, tulis
`bukan (a == b)` atau `a != b`. `xor` ialah XOR bit bagi integer; `^` tidak lagi
digunakan. Perkataan ini tidak boleh menjadi nama.

<!-- doc-test: output 1 -->
```ldx
let age: I64 = 20;
let member: Bool = false;
if age >= 18 and not member or age > 60 begin print 1; end
```

<!-- doc-test: output 1 -->
```ldx
BINA umur: I64 = 20;
BINA ahli: Bool = palsu;
JIKA umur >= 18 dan bukan ahli atau umur > 60 MULA PAPAR 1; TAMAT
```

<!-- doc-test: output 4 4 -->
```ldx
let bits: I64 = 5 xor 1;
let n: I64 = 3;
let wide: F64 = n as F64;
print bits;
print (wide * 1.5) as I64;
```

<!-- doc-test: output 4 4 -->
```ldx
BINA bit: I64 = 5 xor 1;
BINA n: I64 = 3;
BINA lebar: F64 = n SEBAGAI F64;
PAPAR bit;
PAPAR (lebar * 1.5) SEBAGAI I64;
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

A program that is running reports a failure with a number, such as
`logicodex-rt:1001` for an index outside an array, and ends with exit code 70.

**A full stack (1009).** Each call uses a part of the stack. Recursion without an
end, or very large arrays in recursive functions, can fill it. Check the condition
that ends the recursion, or use a loop. Limits of this report:

- It exists on Linux x86_64. Freestanding and WebAssembly programs do not have it.
- When the stack becomes full inside a C library, the program can end with a
  segmentation fault instead.
- The compiler can turn endless recursion into an endless loop. Such a program does
  not stop, and there is no error.

**Stack penuh (1009).** Setiap panggilan fungsi menggunakan sebahagian stack.
Rekursi tanpa penghujung, atau tatasusunan yang sangat besar dalam fungsi rekursif,
boleh memenuhkannya. Semak syarat yang menamatkan rekursi, atau gunakan gelung.
Laporan ini hanya ada pada Linux x86_64. Jika stack penuh semasa berada dalam
pustaka C, program masih boleh berhenti dengan *segmentation fault*.

## 13. Default tools

Four tools written in Logicodex are part of the compiler binary. They need no
repository and no `LOGICODEX_STD`, but they are built when you call them, so
they need the system linker, as `logicodex compile` does. Hosted Linux x86_64
only.

```bash
printf '30\n5\n12\n' > numbers.txt
logicodex tool sort numbers.txt        # 5, 12, 30 on three lines
logicodex tool sort numbers.txt 30     # found 3
printf 'pear\nfig\npear\n' > names.txt
logicodex tool count names.txt         # 2 pear, 1 fig
printf '9.80\n10\n10.3\n' > readings.txt
logicodex tool tolerance readings.txt 9.80 10.20
# total 3, pass 2, fail 1, invalid 0, lowest 9.8, highest 10.3; exit 1
printf '123456789' > report.txt
logicodex tool bytes report.txt        # bytes 9, lines 1, sum 221, crc32 3421780262
```

`logicodex tool` or `logicodex tool list` shows the tools.
`logicodex tool sort --help` (or `-h`, as the only word) shows one tool.

Every word after the tool name belongs to the tool, such as `-5`, `--lang` or a
file name with a leading dash, so put global options before `tool`:
`logicodex --lang ms tool list`. A file named `--help` is reached as `./--help`.

Limits:

| What | Limit |
|---|---|
| `FILE` argument | 4096 bytes |
| `NUMBER`, `MIN`, `MAX` arguments | 64 bytes |
| a line read by `sort`, `count` or `tolerance` | 4096 bytes |
| `sort` | 10,000 numbers |
| `count` | 1,000 different lines of at most 64 bytes |

An argument cannot contain a line end.

| Exit code | Meaning |
|---|---|
| 0 | done; for `tolerance`, no value failed and no line was invalid |
| 1 | done; for `tolerance`, at least one value failed or one line was invalid |
| 2 | wrong or missing argument, or unknown tool name |
| 3 | file not found, or no permission |
| 4 | the file is not UTF-8 text |
| 5 | another read or write error |
| 6 | a limit of the tool was reached |
| 7 | the input has a line that `sort` cannot read as a number |
| 8 | the tool could not be built or started (linker, build, temporary folder, start, unsupported host) |
| 128 + n | the tool was ended by signal n |

The tool is built in a new private folder (mode 0700) under `TMPDIR`, which is
removed as soon as the program has started. Limitation: if `logicodex` is killed
during the short build, that folder may stay behind.

## 14. Practical workflow

1. Start from `README.md` and this handbook.
2. Put a small program in a `.ldx` file.
3. Run `logicodex check file.ldx`.
4. Fix the reported `LDX-` code and position.
5. Compile only after checking succeeds.

Every positive `ldx` block in this handbook, the README, and
`examples/README.md` is exercised by the documentation example test. A block
marked `<!-- doc-test: error LDX-xxxx -->` is an intentional negative case and
must state the expected code. `<!-- doc-test: output 1 2 -->` compiles and runs the
block and compares what it prints, with line endings written as spaces.
