# PR-17 I/O evidence (amendment A17-2.3)

Research-only evidence for the closure records (PR-29/PR-30). Nothing in
`src/`, `tests/`, Cargo or the Makefile references this directory; delete it to
remove it. It changes no behaviour.

**Not claimed:** MEM-B closed, Stage B closed, a runtime sandbox. Grants
authorize I/O at compile time (`check`/`compile`); a compiled program performs
the I/O its source contains (A17-2.2).

## Re-run

Hosted Linux x86_64 with the pinned Rust toolchain, `cc`/`ld`, `nm`, Python 3.

```
python3 research/prototypes/std_io_evidence/run_evidence.py            # rewrite evidence.json
python3 research/prototypes/std_io_evidence/run_evidence.py --check    # exit 1 if this run differs from evidence.json
```

The runner builds `target/debug/logicodex`, compiles each fixture program in a
scratch directory, runs it natively and records, per scenario, the command,
exit code, SHA-256 of stdout and stderr (scratch and repository paths
normalised to `<work>`/`<repo>`), short outputs verbatim, and `nm -u` results.
There are no timestamps; JSON keys are sorted, so two runs are byte-identical.
Exit code 0 means every scenario passed. Fixture programs use the exit code to
report the I/O result: `Ok(n)` is `n`; `Err` is `100 + tag` (100 NotFound,
101 PermissionDenied, 102 TooLarge, 103 InvalidUtf8, 104 EndOfInput,
105 Interrupted, 106 Other). PermissionDenied is skipped when run as root.

## Scenarios

| Group in `evidence.json` | What it proves |
|---|---|
| `io_success` | `stdout_write`/`stderr_write` (no grant, byte counts), `file_write_text` then `file_read_text`, `file_exists` true/false, `stdin_read_line` (newline stripped) |
| `io_errors` | NotFound (read and write), PermissionDenied (read-only dir; mode 000), TooLarge, InvalidUtf8, EndOfInput, Other (closed stdout, directory path); the buffer is empty after every error |
| `target_rejection` | each of the six intrinsics on `freestanding` and `wasm` fails with `IoUnavailableOnTarget`, even with every grant |
| `capability_denied_and_granted` | `file_read_text`/`file_exists`/`file_write_text` on `check` and `compile`: denied by default (`IoCapabilityDenied`), granted by `--grant` and by `[capabilities]` in `logicodex.toml`, not covered by the other storage grant; console needs no grant on hosted Linux; unknown grant rejected; no `run` subcommand |
| `invalid_utf8_and_capacity_n_n_plus_1` | valid 2/3/4-byte scalars; nine invalid sequences; TooLarge beats InvalidUtf8; file and stdin capacity N succeeds, N+1 is TooLarge with no partial content (stdin leaves later input unread) |
| `fd_cleanup` | 300 rounds of success, TooLarge, InvalidUtf8, NotFound, write and probe under `ulimit -n 32`; afterwards `/proc/self/fd/3..15` do not exist (control: `/proc/self/fd/0` does) |
| `object_symbols` | freestanding `nm -u` is empty; the hosted object using all six intrinsics has the same undefined symbols as an I/O-free one (here: none) and none of malloc/free/memcpy/memset/read/write/open/close |
| `eintr_and_short_write` | the four JIT unit tests in `src/codegen.rs` that script `-EINTR` and short writes into the production retry and write loops: retry at most 8 times then `Interrupted`; short writes continue; zero progress is `Other`; progress is not counted against the EINTR bound; errno mapping. A native run cannot raise EINTR deterministically, so this is the evidence for `Interrupted` |
| `std_io_stage_b_suite` | per-test results of `cargo test --test std_io_stage_b` (existing suite) |

`evidence.json` is the output of one run at the PR-17 head (the commit that
adds this directory); `summary.all_passed` is `true`.
