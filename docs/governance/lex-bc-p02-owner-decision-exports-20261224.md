# Owner decision — P0-2 exports, imports, duplicates and generated names

**Decision ID:** `OD-LEX-BC-P02-01`
**Date drafted:** 2026-12-24
**Answers:** `OWNER-QUESTION — LEX-BC Stage 1 CARD 2 / P0-2 first PR` (2026-12-24)
**Addressed to:** implementation agent (Awang)
**Base checked:** `e9b4229f9abc6dfb8e0268ee12b5eb7fba32b7fc` (`main` after PR #242)
**Extends:** `OD-LEX-BC-RFC-APPROVAL-01`; RFC P0-2, sections 6.1 and 7
**Commit this file verbatim as:** `docs/governance/lex-bc-p02-owner-decision-exports-20261224.md`, in the first P0-2 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: private types in public signatures (question 1) | **ACCEPT** |
| Section 3: qualified generic types and patterns (question 2) | **ACCEPT** |
| Section 4: direct import required (question 3) | **ACCEPT** |
| Section 5: duplicate declarations (questions 4 and 5) | **ACCEPT** |
| Section 6: generated-name collisions (question 6) | **ACCEPT** |
| Section 7: performance evidence | **ACCEPT** |
| Section 8: PR split and RFC update | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-24, 05:07 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve |
| Scope of signature | This decision only. It does not merge any PR or authorize Stage 2, Stage 3 or P0-5. |

---

## 1. Answers in short

| # | Question | Answer |
|---|---|---|
| 1 | Private type in a public signature | **A**, for imported modules only |
| 2 | Qualified generic types and patterns | **Neither.** New additive variants with a separate `module` field |
| 3 | Transitive module visibility | **B.** A direct import is required |
| 4 | Other duplicate declarations | **A**, for the list in section 5 |
| 5 | Where duplicates are checked | **A** |
| 6 | Module-name collision | **A, corrected.** Compare generated names, not module names |

All programs below were compiled and run on the base.

---

## 2. Private types in public signatures

Reject when a `public` item of an **imported** module exposes a private type of that module. This covers function parameters and return types, struct fields, enum payloads and constant types, including types nested in arrays, `Option`, `Result` and generic arguments. A type parameter is not a private type.

Report it at the exposing item, even when the importer does not use that item. Name the module, the public item and the private type.

**The root file is not checked.** This runs today and prints 5, and RFC section 7 promises no change for single-file programs:

```text
struct Kx begin a: I64; end
public function mk() -> Kx begin return Kx(5); end
```

---

## 3. Qualified generic types and patterns

Do not store a dotted name in an existing `name` or `enum_name` field. Every reader would have to split the text again, and `Type::Generic.name` already feeds instance names and messages. Do not add fields to existing variants either: that would be a second breaking change.

`ast::Type` and `ast::MatchPattern` are `#[non_exhaustive]`, so add:

- `Type::Qualified { module, name }`, as in the RFC;
- `Type::QualifiedGeneric { module, name, args }`;
- `MatchPattern::QualifiedVariant { module, enum_name, variant, bindings }`;
- `Expr::QualifiedEnumConstruct`, as in the RFC, also for a variant without payload.

`module` holds the full dotted path (`a.b` in `a.b.Point`). Append the new names to the inventory test.

Type identity is the defining module plus the name. It is never the text the importer wrote.

---

## 4. A direct import is required

A module may name an item of another module only if it imports that module itself.

**Why not option A.** RFC P0-2 rejects re-export. Transitive visibility would make every import a re-export, so a library could not change its own imports without breaking its users.

**The base is inconsistent**, because it only asks whether the target was already lowered:

| Program | Base | New rule |
|---|---|---|
| Root imports `a`; `a` imports `b`; root calls `b.f()` | runs | rejected |
| Root imports `b`, then `a`; `a` calls `b.f()` without importing `b` | runs | rejected |
| The same with the two imports swapped | rejected | rejected |

**Rules.**

- It applies to functions, types, constructors, variants, patterns and constants, in the root and in imported modules.
- A **value** whose type comes from a module that is not imported may still be held, passed and returned, and its fields may be read. Only *writing* the module's name needs the import.
- Importing the same module twice stays accepted.
- The message says that the module is not imported and names the `import` line to add. It is separate from "private" and "not found".

**Checked with a prototype for functions:** all three programs are rejected, and direct imports still run. In the full test suite only four tests fail, and all four check recorded source line numbers that the prototype moved. No `.ldx` file in the repository uses a `core` or `std` module it does not import.

This newly rejects accepted multi-module programs. The owner accepts that.

---

## 5. Duplicate declarations

Reject, within one module, a second declaration of the same name in each group:

| Group | Base today |
|---|---|
| Parameters of one function, generic function, actor or `extern` function | accepted; `f(1, 2)` returns 2 |
| Type parameters of one declaration (`f<T, T>`) | accepted |
| Variants of one plain or generic enum | accepted |
| Types: structs, plain enums and generic enums together | accepted |
| Callables: functions, generic functions and `extern` functions together | see below |
| A struct and a callable, because a struct name is also its constructor | rejected with an internal "callable metadata" message |

For callables, two plain functions are already rejected. Two generic functions are accepted. A generic and a plain function with the same name are accepted, and **the plain one is silently ignored**: `f(3)` printed 3 where the plain `f` returns 9. A function and an `extern` function are rejected with the internal message.

**Stays accepted:** the same name in two modules; an actor that shares a name with a function or a struct; a repeated identical `extern` declaration. Struct fields are already rejected and do not change. Constants join these rules in the `const` PR.

**Where.** One check on the AST of every module, root and imported, in the existing lowering step before monomorphization. It must run before generic declarations are removed or instantiated. `semantic_gate` keeps its duplicate-function check. No HIR field changes.

**Report** the second declaration's position and the name as written in the source, never a generated name. Use the existing `DuplicateDefinition` code. Where an AST node has no span of its own for the name, use the nearest enclosing span. Do not add one.

---

## 6. Generated-name collisions

Do not reject two modules because their names collide. This runs today and prints 1 and 2, and it must keep running:

```text
import a.b;      // exports f
import a_b;      // exports g
```

Comparing module names also misses a second case. Item `b__f` in module `a` and item `f` in module `a__b` both become `__ldx_mod_a__b__f`.

**Rule.** Keep one table for the whole graph, from generated name to its source identity (module, item and, for an instance, its type arguments). If a name is already there with a **different** identity, reject it before code generation. Name both source items (`a.b.f` and `a_b.f`), never the generated name. This covers functions, types and generic instances. A type argument from a module must carry its module, so that `Box<a.Point>` and `Box<b.Point>` are two instances.

Do not change the mangling scheme. Existing symbols, and the baseline records that contain them, stay as they are.

---

## 7. Performance evidence

Confirmed, with no budget change:

- Use the three post-#240 inputs in `research/performance/lex-bc-performance-base-20261223.md`: `compile_generics_400`, `compile_modules_15x80` and `compile_matching_250`.
- Same host, pinned toolchain and at least 10 samples per item. Build the PR's parent and its head, and alternate them in the same run. Judge the difference between those two, and quote the recorded table for reference only.
- Budget: Δ ≤ max(2%, N), with N from the same run. When N is above 10%, report and do not gate. A miss is listed for the owner and is not an automatic stop.
- Runtime and binary size are reported in the Stage 1 report. Report them earlier only if a PR changes generated code for single-file programs.

---

## 8. PR split and RFC update

1. **PR 1:** section 5 (duplicates) and the test rename. It is small and does not depend on the module work.
2. **PR 2:** exports, qualified names, direct imports and one monomorphization over the graph (sections 2, 3, 4 and 6). Split it again if it passes the size limit.
3. **PR 3:** `const`.

Each PR stops for review. PR 1 also updates the RFC: the additive variants of section 3 in P0-2, and in section 7 the P0-2 row, which must list the duplicate rejections and the direct-import rule.

**Tests, in Malay and English:** one negative case for each group in section 5; every row in section 4 with both import orders; both collision forms and the `a.b` / `a_b` program that must keep running; the root program in section 2.

**Record, do not fix here:** a plain `function` directly after an `extern "C" fn ...;` line is parsed as another `extern` function, so a valid program is rejected with "expected ; after extern function declaration". List it in the PR body as a finding for the owner.

If a program outside these lists becomes rejected, stop and ask.

*End of decision.*
