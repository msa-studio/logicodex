# Stage B R9 — native runtime evidence for D2 bounds/failure (research only)

Research-only, disposable package. Delete this directory to remove it; nothing
references it. It changes no `src/`, `tests/`, Cargo, Makefile, governance, or
architecture file.

## Evidence labels (precise)

| Case | Label |
|---|---|
| hosted in-range | **Hosted Linux x86_64 native execution observed** |
| hosted out-of-range | **Hosted Linux x86_64 native execution observed** |
| hosted negative out-of-range | **Hosted Linux x86_64 native execution observed** |
| freestanding out-of-range | **Freestanding LLVM IR trap observed — not runtime execution** |

**No memory-model selection. No Stage B closure.** M00/M13/M14/M15 are not
ranked or chosen, and this evidence does not close any Stage B milestone.
Baseline: `409d3a4` (`fix: enforce checked layout and array bounds (#135)`),
rustc 1.100.0.

## Observed results

| Case | Fixture | Exit code | Stderr |
|---|---|---|---|
| hosted in-range | `fixtures/hosted_in_range.ldx` | 20 | empty |
| hosted out-of-range (index 3, len 3) | `fixtures/hosted_out_of_range.ldx` | 70 | `logicodex-rt:1001\n` |
| hosted negative (index `0 - 1`) | same fixture, index replaced | 70 | `logicodex-rt:1001\n` |
| freestanding out-of-range | `fixtures/freestanding_out_of_range.ldx` | compile 0, not run | n/a |

Freestanding compile output (`--target freestanding --emit-ir`) contains
`%array_in_bounds = icmp ult i64 ..., 3`, the `array_bounds_fail` block calling
`@__logicodex_index_oob`, and `call void @llvm.trap()` inside it. The object
was never executed.

## Reproduce from a clean checkout

Linux x86_64 with the pinned toolchain and a C toolchain (`cc`, `ld`).

```
git checkout 409d3a4d84c33be4a6d024a8f91471fd90e7e3b7
cargo build --locked
B=target/debug/logicodex
F=research/prototypes/native_runtime_evidence/fixtures
T=$(mktemp -d)

# hosted in-range: expect exit 20, empty stderr
$B compile $F/hosted_in_range.ldx -o $T/in
$T/in 2>$T/in.err; echo "exit=$?"; wc -c < $T/in.err        # exit=20, 0

# hosted out-of-range: expect exit 70, stderr "logicodex-rt:1001\n"
$B compile $F/hosted_out_of_range.ldx -o $T/oob
$T/oob 2>$T/oob.err; echo "exit=$?"; od -c $T/oob.err      # exit=70, logicodex-rt:1001\n

# negative out-of-range: expect exit 70, same stderr
sed 's/let i: I64 = 3;/let i: I64 = 0 - 1;/' $F/hosted_out_of_range.ldx > $T/neg.ldx
$B compile $T/neg.ldx -o $T/neg
$T/neg 2>$T/neg.err; echo "exit=$?"; od -c $T/neg.err     # exit=70, logicodex-rt:1001\n

# freestanding: compile only, inspect IR, do not run
$B compile $F/freestanding_out_of_range.ldx --target freestanding --emit-ir -o $T/fs
grep -n 'llvm.trap\|array_in_bounds\|array_bounds_fail\|__logicodex_index_oob' $T/fs.ll
```

Validate the recorded observations:

```
python3 -I research/prototypes/native_runtime_evidence/validate_evidence.py
```

The validator checks `evidence.json` (case ids, evidence classes, exit codes,
stderr, IR markers, `claims`, fixture presence, non-empty limitations) and exits
1 on any mismatch. It does not rebuild or rerun the compiler.

## Limitations

See `limitations` in `evidence.json`. In short: one host, one run, read
indexing only; freestanding is IR inspection, not execution.
