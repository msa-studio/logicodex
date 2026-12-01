# Stage B Common Foundation Audit — R1 Source Findings

**Baseline:** `b462747b7b258ffabc5b2d9d4e87b3133186a6dd`
**Branch:** `research/stage-b-memory-model-hybrid-candidates-20261201`
**Status:** research findings; no production fix authorized

This audit independently verifies current source facts before candidate prototypes. Findings affect all or multiple candidates and must not be charged to one memory model alone.

## F-LO-001 — LayoutEngine ignores supplied target

- **Source:** `src/layout.rs:83-90`, `LayoutEngine::new`.
- **Observed behavior:** the constructor accepts `_target: &TargetLayout` but stores `TargetLayout::native()` instead of the supplied target.
- **Impact:** 32-bit/custom target pointer size and alignment cannot flow through this constructor. This directly affects target-correct handles, headers, regions, pools, strings, and aggregate layout.
- **Affected criteria:** DS-4, HG-4; common foundation for every candidate.
- **Evidence class:** `SOURCE_VERIFICATION`.
- **Closure condition:** a scoped experiment or authorized fix must prove that supplied target layout is preserved, with 32-bit/64-bit/custom tests and LLVM DataLayout comparison. Production correction requires separate authorization.

## F-LO-002 — Layout arithmetic has overflow-risk paths

- **Source:** `src/layout.rs:148-151`, array layout uses `saturating_mul`; `src/layout.rs:198-208`, `align_to` adds padding without checked overflow.
- **Observed behavior:** array size overflow saturates rather than producing a structured failure; alignment addition is not checked.
- **Impact:** representation and allocation-size calculations can become non-faithful or silently mis-sized under large inputs.
- **Affected criteria:** DS-4, HG-4; common foundation.
- **Evidence class:** `SOURCE_VERIFICATION`.
- **Closure condition:** define checked size/alignment arithmetic and deterministic failure behavior, then test overflow and boundary cases. Do not silently change production code in this research branch.

## F-ARR-001 — Current semantic gate does not prove array bounds

- **Source:** `src/semantic_gate.rs:1394-1436`, `check_index_expression`.
- **Observed behavior:** the active semantic gate checks that the base is a local fixed array and that the index is integer, but does not check a constant index against array length and has no visible dynamic bounds proof in this function.
- **Lowering:** `src/codegen.rs:2072-2111`, `emit_hir_index_load` and `emit_hir_index_store` lower directly through `build_in_bounds_gep`.
- **Tests observed:** `tests/cpb_fixed_array_boundary.rs:61-112` covers valid fixed-array indexing, literal length/type errors, and boolean index rejection; it does not establish negative/out-of-range execution behavior.
- **Impact:** `inbounds` GEP is not itself a bounds check. An out-of-range index path requires explicit semantic/runtime enforcement before lowering.
- **Affected criteria:** HG-3, HG-6; common foundation and first-slice safety.
- **Evidence class:** `SOURCE_VERIFICATION` plus `TEST_INVENTORY`.
- **Closure condition:** add an isolated negative probe that proves compile-time rejection for constant invalid indices and deterministic runtime failure for dynamic invalid indices, or explicitly narrow the supported first slice. Validate no undefined behavior reaches LLVM.

## F-LEG-001 — Legacy bounds check cannot be counted as active evidence

- **Source:** `src/semantic.rs:668-700`, `validate_buffer_index`.
- **Observed behavior:** the legacy semantic path performs a constant buffer-index check and comments that runtime indices are enforced by provenance. Current authority marks `semantic.rs::Analyzer` as `LegacyReferenceOnly`.
- **Impact:** this is useful historical evidence but cannot prove the active HIR/`semantic_gate` path. It also creates a risk of false confidence if test coverage exercises only the legacy path.
- **Affected criteria:** semantic authority, HG-1, HG-3, HG-6.
- **Evidence class:** `SOURCE_VERIFICATION`.
- **Closure condition:** trace active source → HIR → `semantic_gate` → LLVM for each safety test; exclude legacy-only results from production qualification.

## F-REP-001 — Integer representation is not aligned across layout and codegen

- **Source:** `src/layout.rs:182-194` distinguishes integer widths; `src/codegen.rs:2117-2137` states that all integer widths collapse to LLVM `i64`.
- **Observed behavior:** LayoutEngine reports width-sensitive primitive sizes, while HIR codegen uses a uniform i64 model for integer types.
- **Impact:** target-correct size/ABI/layout evidence may not correspond to generated representation for narrow integers. This affects values, headers, handles, counters, arrays, and FFI boundaries.
- **Affected criteria:** DS-4, HG-4; common foundation.
- **Evidence class:** `SOURCE_VERIFICATION`.
- **Closure condition:** establish an explicit compatibility contract or isolate the mismatch as a known research limitation; any production correction requires separate authorization and fixed-width regression tests.

## R1 disposition

These findings are common foundation gaps, not candidate eliminations. They must be carried into the comparative plan so every candidate is evaluated against the same corrected or explicitly bounded foundation. Experimental prototypes may use isolated compatibility shims only when the shim is documented, reversible, and not mistaken for production behavior.

No production source change, Stage B closure, model selection, or implementation authorization follows from this audit.
