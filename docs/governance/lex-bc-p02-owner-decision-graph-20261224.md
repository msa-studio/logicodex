# Owner decision — P0-2 PR 2: split, graph lowering, harness and messages

**Decision ID:** `OD-LEX-BC-P02-02`
**Date drafted:** 2026-12-24
**Answers:** `OWNER-QUESTION — LEX-BC Stage 1 CARD 2 / P0-2 PR 2` (2026-12-24), questions Q1 to Q9
**Addressed to:** implementation agent (Awang)
**Base checked:** `73f1e1df393dee9d6cbd4beb3a6b0969c747b7bd` (`main` after PR #243)
**Extends:** `OD-LEX-BC-P02-01`; supersedes part of `OD-LEX-HF3-IMPORTED-ENUM-01` (section 5)
**Commit this file verbatim as:** `docs/governance/lex-bc-p02-owner-decision-graph-20261224.md`, in PR 2a

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: split into 2a and 2b (Q1) | **ACCEPT** |
| Section 3: one public graph entry (Q2) and file layout (Q4) | **ACCEPT** |
| Section 4: harness change and baseline records (Q3) | **ACCEPT** |
| Section 5: built-in generic enums in imported modules (Q5) | **ACCEPT** |
| Section 6: codes, keys and texts (Q6), and Q7 to Q9 | **ACCEPT** |
| Section 7: stop conditions | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-24, 07:19 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve |
| Scope of signature | This decision only. It does not merge any PR or authorize Stage 2, Stage 3 or P0-5. |

---

## 1. Answers in short

| # | Answer |
|---|---|
| Q1 | Approve 2a and 2b, with the contents in section 2 |
| Q2 | **Changed.** The public entry lowers the whole graph. `monomorphize_graph` stays internal |
| Q3 | Approve, **once, in 2a** |
| Q4 | Approve both paths |
| Q5 | Confirm, in 2b only, with the table in section 5 |
| Q6 | **Changed in part.** One additive code for private access. `hir.qualified_type_private` does not exist today and is new |
| Q7 | Approve `{ module, enum_name, variant, args, span }` |
| Q8 | Approve the boundary; DF-7 owns the display |
| Q9 | Approve both parts |

---

## 2. Split (Q1)

**PR 2a**

- `public` structs and plain enums from imported modules; `Type::Qualified`, `Expr::QualifiedEnumConstruct`, `MatchPattern::QualifiedVariant`;
- direct imports, for functions and types;
- private types in public signatures;
- generated-name collisions for functions and types;
- the graph entry of section 3 and the harness change of section 4.

A generic declaration in an imported module stays rejected in 2a. A type from an imported module used as a type argument in the root (`Option<a.Point>`, or `id(p)` with `p: a.Point`) is either correct or rejected with a message. It must never select an instance of a different type with the same short name.

**PR 2b**

- one monomorphization over the graph, `Type::QualifiedGeneric`, generic functions and enums from imported modules, and collisions between instances;
- section 5;
- two gaps that exist on the base and that only the graph can close:

| Program | Base |
|---|---|
| Imported `g` returns `Option<Bool>` or `Option<U8>`; the root binds it to the same type | rejected: "expected Struct(StructLayoutId(4)), got Option { some: TypeId(0) }". The same code in one file runs |
| Root generic call `id(b.f())`, with `b.f` returning `I64` | rejected: `T` cannot be inferred |

Both must run after 2b, with the same output as the single-file form.

**Size.** The limit is 600 changed source lines per PR. Tests, documents, dictionaries and JSON records do not count. If a PR passes the limit, split it again without asking, keep the order, and say so in the PR body.

---

## 3. One public graph entry (Q2, Q4)

`monomorphize_graph` alone would leave the merge loop copied in two places, `src/driver.rs` and the harness. That copy is the reason for Q3. Move the loop itself:

```rust
// src/hir/lowering/graph.rs
impl LoweringContext<'_> {
    pub fn lower_module_graph(
        &mut self,
        graph: ModuleGraph,
        selection: TestSelection,
    ) -> Result<LoweredModule, GraphLoweringError>;
}

#[non_exhaustive]
pub enum GraphLoweringError {
    /// `module` is empty for the root.
    Diagnostics { module: String, diagnostics: Vec<Diagnostic> },
    /// Conflicting callable or builtin metadata; the existing driver text.
    Internal(String),
}
```

- `src/driver.rs` calls it and keeps today's error output for the root and for imported modules, byte for byte.
- A program without imports keeps its current path.
- Any graph monomorphization function is internal to `hir`. `monomorphize`, the per-module functions and the fields of `LoweringContext` do not change.
- `hir` already uses `module_loader`, so this adds no dependency edge.
- Adjust a detail of the signature if the compiler requires it, and list it in the PR body. Do not add a second public entry.

The paths `src/hir/lowering/graph.rs` and `tests/lex_bc_p02_modules.rs` are approved. File names never need an owner question.

---

## 4. Harness and baseline records (Q3)

In 2a, replace the copied loop in `lower` of `tests/support/mod_bc_capture.inc` with a call to `lower_module_graph`. Update `research/mod_bc/harness-lock.json` under rule 2.3 of `OD-MOD-BC-MOD-01B-01`: new hash, and an `updates` entry that names this decision. Nothing else in the harness or the corpus changes. 2b then needs no harness change.

**Records.**

| PR | Rule |
|---|---|
| 2a | Every record stays byte-identical |
| 2b | Byte-identical is expected. A `hir`, `ir` or `nm` record may change only for a corpus program that imports a module, as RFC section 7 allows |

The corpus has three such files: `lib/std/path.ldx`, `tests/fixtures/stage_b_integration/p07_std_path_text.ldx` and `tests/fixtures/stdlib_contracts/negative/forbidden_import_test.ldx`. If 2b changes one of those records, declare each one with its reason and add a successor baseline; no question is needed. A changed `run`, `check` or `gate_check` record, or any record of a single-file program, is a stop.

The corpus therefore covers module lowering only lightly. The new tests must carry the proof: compile **and run** the programs, not only check them.

---

## 5. Built-in generic enums in imported modules (Q5)

From 2b, this replaces section 2 of `OD-LEX-HF3-IMPORTED-ENUM-01`:

| In an imported module | After 2b |
|---|---|
| `Option::Some(5)`, `Result::Ok(5)` and the same forms as `match` arms | Accepted, same meaning as in the root file |
| `Option::None` | Accepted |
| `Some(5)`, `None` and `match` on `Option<I64>` | Unchanged |
| A generic enum or generic function declared in the module | Accepted |
| `Res::Good(5)`, or the same arm, with `Res` declared **only in the root file** | **Stays rejected**, same code and key. An imported module cannot name the root |

Change the tests of the first two rows to positive tests in 2b, and keep both tests of the last row as they are. In 2a, all of them stay unchanged.

---

## 6. Messages and shapes (Q6 to Q9)

**Code.** RFC section 6.4 already approves an additive code for private exports. Add **one** code, `PrivateItemAccess`, with its registry row and freeze test. `ParserUnsupportedFeature` tells the user the wrong thing. Use the new code for the existing `hir.qualified_function_private` too, so that one failure has one code; its key and text do not change, and no baseline record contains it.

| Key | Code | Parameters |
|---|---|---|
| `hir.module_not_imported` | `UnknownName` | `module` |
| `hir.private_type_in_public_item` | `PrivateItemAccess` | `module`, `item`, `type_name` |
| `hir.qualified_type_private` (new) | `PrivateItemAccess` | `module`, `type_name` |
| `hir.qualified_type_not_found` (new) | `UnknownType` | `module`, `type_name` |
| `hir.generated_name_collision` | `DuplicateDefinition` | `first`, `second` |

| Key | English | Malay |
|---|---|---|
| `hir.module_not_imported` | Error: Module `{module}` is not imported in this file; add `import {module};` | Ralat: Modul `{module}` tidak diimport dalam fail ini; tambah `import {module};` |
| `hir.private_type_in_public_item` | Error: Public item `{module}.{item}` exposes private type `{type_name}`; declare `{type_name}` as `public` | Ralat: Item awam `{module}.{item}` mendedahkan jenis persendirian `{type_name}`; isytiharkan `{type_name}` sebagai `public` |
| `hir.qualified_type_private` | Error: Type `{module}.{type_name}` is private (not declared `public`); it cannot be used from outside module `{module}` | Ralat: Jenis `{module}.{type_name}` adalah persendirian (tidak diisytiharkan `public`); ia tidak boleh digunakan dari luar modul `{module}` |
| `hir.qualified_type_not_found` | Error: Type `{module}.{type_name}` was not found | Ralat: Jenis `{module}.{type_name}` tidak ditemui |
| `hir.generated_name_collision` | Error: `{first}` and `{second}` produce the same internal name; rename one of them | Ralat: `{first}` dan `{second}` menghasilkan nama dalaman yang sama; namakan semula salah satu |

An unknown variant uses the existing `hir.enum_variant_not_found`, with `enum_name` written as `module.Enum`. An unknown constructor uses the existing `hir.qualified_function_not_found`.

`hir.module_unsupported_construct` says that modules support only `function` definitions. That becomes false in 2a and again in 2b. Correct its text, in both languages, in each PR.

**Q7.** Approved as proposed. A variant without payload has empty `args`.

**Q8.** Do not change the renderer. New messages name the module and the source item in their text, because the file name is missing until DF-7. If an **existing** message now shows a generated name for an imported type, list it in the PR body for DF-7. Do not fix it here.

**Q9.** Give `hir.module_not_imported` only when the module is in the loaded graph. Otherwise use the existing not-found path, and never load a file only to improve a message. Test bodies of imported modules stay unlowered and unchecked. The resolution of a local variable that has a module's name does not change.

---

## 7. Stop conditions

Your list is accepted with these corrections:

- **Records:** section 4 replaces "any locked baseline record changes".
- **Size:** section 2 replaces the size stop.
- **Rejections:** `OD-LEX-BC-P02-01` and this decision together are the list of allowed new rejections.

A change in `semantic_gate`, codegen, `types`, the mangling scheme, a HIR variant or field, or a new dependency edge stays a stop.

Start with PR 2a. Stop for review when it is open. 2b starts after 2a merges.

*End of decision.*
