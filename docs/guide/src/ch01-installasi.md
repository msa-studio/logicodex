> **Historical documentation (2026-12-28):** This file is retained as an archive of the earlier design/guide set. It is not the current language authority. For current behavior, read [`README.md`](../../../README.md), [`docs/HANDBOOK.md`](../../HANDBOOK.md), and [`docs/CAPABILITY_MATRIX.md`](../../CAPABILITY_MATRIX.md).

# Chapter 1: Pemasangan dan Konfigurasi

Panduan ini membantu anda memasang Logicodex dan menyediakan persekitaran pembangunan.

---

## Keperluan Sistem {#keperluan}

### Minimum

| Komponen | Versi | Keterangan |
|---|---|---|
| **Rust** | 1.100.0 | Dipin oleh `rust-toolchain.toml` |
| **LLVM** | 23 | Backend code generation (inkwell `llvm23-1`) |
| **OS** | Linux x86_64 | Platform utama yang disokong |
| **RAM** | 4GB | Untuk kompilasi |
| **Storage** | 2GB | Untuk source dan build artifacts |

### Disyorkan

| Komponen | Versi | Keterangan |
|---|---|---|
| **Rust** | 1.100.0 | Sama seperti CI |
| **LLVM** | 23.1.6 | Versi tepat yang digunakan CI Linux |
| **OS** | Linux x86_64 atau macOS | Kedua-dua disokong penuh |
| **RAM** | 8GB | Untuk kompilasi pantas |
| **Raylib** | 5.0+ | Untuk grafik dan audio (pilihan) |

### Pilihan

| Komponen | Versi | Keterangan |
|---|---|---|
| **wasm-ld** | Terkini | Untuk target WASM |
| **pkg-config** | Terkini | Untuk auto-detect Raylib |
| **Valgrind** | Terkini | Untuk memory leak checking |
| **Python 3** | 3.10+ | Untuk benchmark scripts |

---

## Memasang dari Sumber {#sumber}

### 1. Pasang Rust

```bash
# Menggunakan rustup (disyorkan)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env

# rust-toolchain.toml memasang Rust 1.100.0 secara automatik
rustc --version
```

### 2. Pasang LLVM

```bash
# Ubuntu 24.04 (apt.llvm.org, LLVM 23)
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://apt.llvm.org/llvm-snapshot.gpg.key \
  | sudo gpg --dearmor -o /etc/apt/keyrings/llvm-snapshot.gpg
echo 'deb [signed-by=/etc/apt/keyrings/llvm-snapshot.gpg] https://apt.llvm.org/noble/ llvm-toolchain-noble-23 main' \
  | sudo tee /etc/apt/sources.list.d/llvm23.list
sudo apt-get update
sudo apt-get install -y llvm-23-dev libclang-23-dev libpolly-23-dev libzstd-dev libxml2-dev pkg-config

# macOS (garis major LLVM 23; patch tidak dijamin sama dengan Linux)
brew install llvm
export LLVM_SYS_231_PREFIX="$(brew --prefix llvm)"

# Arch Linux (pastikan `llvm-config --version` bermula dengan 23)
sudo pacman -S llvm
```

### 3. Pasang Raylib (Pilihan)

```bash
# Ubuntu/Debian
sudo apt-get install libraylib-dev

# macOS
brew install raylib

# Dari sumber
export RAYLIB_DIR=/path/to/raylib
```

### 4. Klon dan Bina Logicodex

```bash
# Klon repositori
git clone https://github.com/mymsa/logicodex.git
cd logicodex

# Bina
export LLVM_SYS_231_PREFIX=/usr/lib/llvm-23
RUSTFLAGS="-L/usr/lib/llvm-23/lib" cargo build --release --locked

# Hasil binary di:
./target/release/logicodex --version
```

### 5. Verifikasi Pemasangan

```bash
# Jalankan unit tests
cargo test --locked

# Jalankan semua tests
cargo test

# Kompil contoh program
cargo run --release -- examples/01_hello.ldx -o /tmp/hello
/tmp/hello
```

---

## Struktur Projek {#struktur}

```text
logicodex/
├── src/                      # Kod sumber Rust (17,083 LOC)
│   ├── lexer.rs              # Lexer (alias-to-canonical)
│   ├── parser.rs             # Parser (recursive-descent)
│   ├── semantic.rs           # Semantic analyzer
│   ├── hir.rs                # High-level IR
│   ├── codegen.rs            # LLVM code generation
│   ├── ffi/                  # FFI bindings
│   │   ├── raylib.rs         # Raylib safe wrappers
│   │   └── raylib_sys.rs     # Raylib raw bindings
│   ├── tier2/                # Capability + IR
│   │   ├── gate.rs           # Gate logic
│   │   ├── topology.rs       # Topology verification
│   │   ├── capability_ir.rs  # CapabilityGraph IR
│   │   ├── ctl_mapper.rs     # CTL Mapper
│   │   └── shard.rs          # Shard management
│   ├── net/                  # Network reactor
│   │   ├── reactor.rs        # epoll event loop
│   │   ├── connection.rs     # Connection + Taint FSM
│   │   └── sharded_reactor.rs # Sharded reactor
│   └── os/                   # OS-level code
│       ├── syscall.rs        # Direct syscalls
│       ├── startup.rs        # _start for freestanding
│       ├── panic.rs          # Panic handler
│       ├── allocator.rs      # Bump allocator
│       ├── uart.rs           # UART + VGA output
│       ├── interrupts.rs     # IDT + PIC
│       └── target.rs         # Target triple management
├── lib/                      # Library Logicodex (.ldx files)
│   ├── core/                 # Core library
│   │   ├── thread.ldx        # Komen sahaja (tiada deklarasi)
│   │   ├── sync.ldx          # Sejarah: tidak berfungsi
│   │   ├── ring_buffer.ldx   # Sejarah: tidak berfungsi
│   │   ├── scheduler.ldx     # Sejarah: tidak berfungsi
│   │   ├── memori.ldx        # Sejarah: tidak berfungsi
│   │   ├── result.ldx        # Pembantu Result<I64, I64> sahaja
│   │   ├── file.ldx          # Sejarah: tidak berfungsi
│   │   └── capability.ldx    # Sejarah: tidak berfungsi
│   ├── std/                  # Standard library
│   │   └── audio.ldx         # Fail ini tidak wujud
│   └── startup/              # Startup code
│       └── multiboot_header.rs # Multiboot header
├── dict/
│   └── core_map.json         # Alias-to-canonical mapping
├── scripts/                  # Validators (6,675 LOC)
│   └── validators/
│       ├── tier_a_core/      # Tier A (7 validators)
│       ├── tier_b_feature/   # Tier B (13 validators)
│       └── tier_c_stress/    # Tier C (8 validators)
├── benches/                  # Benchmark framework
│   ├── BASELINE.json         # Gold standard
│   ├── harness/              # Runner scripts
│   ├── micro/                # Layer 1: micro-benchmarks
│   ├── reactor/              # Layer 2: reactor throughput
│   ├── stability/            # Layer 3: stability tests
│   └── security/             # Layer 4: security stress
├── tests/                    # Unit tests (9,230 LOC)
├── docs/                     # Dokumentasi
│   ├── ARCHITECTURE.md       # Overview arkitektur
│   ├── GETTING_STARTED.md    # Panduan pemula
│   ├── white-paper/          # Wiki: White Paper
│   └── guide/                # Wiki: Functions And Guide (ini)
├── examples/                 # Contoh program .ldx
├── CHANGELOG.md              # Sejarah perubahan
├── ROADMAP.md                # Hala tuju masa depan
├── README.md                 # Overview projek
└── WHITE_PAPER.md            # White paper asal
```

---

## Ringkasan Perintah CLI

```bash
# Kompilasi ke Native (default)
logicodex input.ldx -o output

# Kompilasi ke WASM
logicodex --target wasm input.ldx -o output.wasm

# Kompilasi ke Freestanding
logicodex --target freestanding input.ldx -o kernel.o

# Kompilasi dengan keamanan tambahan
logicodex --secure input.ldx -o output

# Semak semantik sahaja (tanpa codegen)
logicodex --check input.ldx

# Papar LLVM IR (tanpa codegen)
logicodex --emit-ir input.ldx -o output.ll

# Papar bantuan
logicodex --help
```
