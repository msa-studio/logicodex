//! Card O1, rows A6 and B13: `LayoutEngine` and LLVM agree about each struct.
//! The LLVM types are read from the emitted IR, and measured with the pinned
//! data layout. Every pair of field types is used, in a struct and in an enum.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use inkwell::context::Context;
use inkwell::memory_buffer::MemoryBuffer;
use inkwell::targets::TargetData;
use inkwell::types::{BasicTypeEnum, StructType};
use inkwell::values::{InstructionOpcode, InstructionValue};
use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::os::target::llvm23_contract::X86_64_DATA_LAYOUT;
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::types::layout::{LayoutEngine, LayoutFieldRequest, LayoutRequest};
use logicodex::types::{StructLayout, StructLayoutId, TypeRegistry};

/// A field type and a value of it.
const TYPES: [(&str, &str); 18] = [
    ("I8", "1 as I8"),
    ("U8", "1 as U8"),
    ("I16", "1 as I16"),
    ("U16", "1 as U16"),
    ("I32", "1 as I32"),
    ("U32", "1 as U32"),
    ("I64", "1"),
    ("U64", "1 as U64"),
    ("F32", "1 as F32"),
    ("F64", "1 as F64"),
    ("BOOL", "true"),
    ("Plain", "Plain::B"),
    ("STR[1]", "\"a\""),
    ("STR[9]", "\"abc\""),
    ("[U8; 3]", "[1 as U8, 2 as U8, 3 as U8]"),
    ("[Inner; 2]", "[inner(), inner()]"),
    ("Inner", "inner()"),
    ("Option<I16>", "some()"),
];

const HELPERS: &str = "enum Plain begin A; B; end
enum Either<A, B> begin Left(A); Right(B); Both(A, B); Empty; end
struct Inner begin a: U8; b: I32; c: BOOL; end
function inner() -> Inner begin return Inner(1 as U8, 2 as I32, true); end
function some() -> Option<I16> begin return Some(1 as I16); end
";

/// One function for each pair: `s` makes a struct, `e` an enum instance. A
/// program may have 256 instances, so a pair of payloads has one order.
fn program() -> (String, usize, usize) {
    let (mut source, mut structs, mut enums) = (HELPERS.to_string(), 0, 0);
    for (i, (a, x)) in TYPES.iter().enumerate() {
        for (j, (b, y)) in TYPES.iter().enumerate() {
            structs += 1;
            source += &format!(
                "struct S{i}x{j} begin a: {a}; b: {b}; c: {a}; end\nfunction s{i}x{j}() -> I64 begin let x: {a} = {x}; let y: {b} = {y}; let z: {a} = {x}; let v: S{i}x{j} = S{i}x{j}(x, y, z); return 0; end\n"
            );
            if j >= i {
                enums += 1;
                source += &format!(
                    "function e{i}x{j}() -> I64 begin let x: {a} = {x}; let y: {b} = {y}; let v: Either<{a}, {b}> = Either::Both(x, y); return 0; end\n"
                );
            }
        }
    }
    source += "function main() -> I64 begin return 0; end\n";
    (source, structs, enums)
}

fn registry(source: &str) -> TypeRegistry {
    let dictionary = Path::new(env!("CARGO_MANIFEST_DIR")).join("dict/core_map.json");
    let lexicon = logicodex::lexer::Lexicon::from_path(&dictionary).expect("load dictionary");
    let tokens = logicodex::lexer::Lexer::new(source, &lexicon).tokenize();
    let program = Parser::new(tokens.expect("tokenize"))
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    }
    .lower_program_with_metadata(program)
    .expect("lower");
    types
}

/// The layout of a struct by the engine, from its field types alone.
fn plain_layout(types: &TypeRegistry, name: &str) -> StructLayout {
    let (_, declared) = types.find_struct_by_name(name).expect("a struct");
    let span = logicodex::span::Span::unknown();
    let fields = declared.fields.iter().map(|field| LayoutFieldRequest {
        name: field.name.clone(),
        ty: field.ty,
        span,
    });
    LayoutEngine::native(types)
        .compute_struct_layout(LayoutRequest {
            name: name.to_string(),
            fields: fields.collect(),
            attributes: Vec::new(),
            span,
        })
        .expect("layout")
}

/// What LLVM and the engine do not agree about, for a struct.
fn plain_differences(data: &TargetData, llvm: StructType, engine: &StructLayout) -> Vec<String> {
    let mut found = Vec::new();
    let mut compare = |what: &str, llvm: u64, engine: usize| {
        if llvm != engine as u64 {
            found.push(format!("{what}: {llvm} / {engine}"));
        }
    };
    compare("size", data.get_abi_size(&llvm), engine.total_size_bytes);
    let align = u64::from(data.get_abi_alignment(&llvm));
    compare("alignment", align, engine.alignment_bytes);
    for (index, field) in engine.fields.iter().enumerate() {
        let index = index as u32;
        let ty = llvm.get_field_type_at_index(index).expect("a field");
        compare(&field.name, data.get_abi_size(&ty), field.size_bytes);
        let offset = data.offset_of_element(&llvm, index).expect("an offset");
        compare(&field.name, offset, field.offset_bytes);
    }
    found
}

/// Fields of an enum instance that are not inside its storage, not aligned, or
/// on the tag.
fn tagged_differences(size: u64, engine: &StructLayout) -> Vec<String> {
    let tag = engine.fields[0].size_bytes;
    let fields = engine.fields.iter().enumerate();
    fields
        .filter(|(index, field)| {
            field.offset_bytes as u64 + field.size_bytes as u64 > size
                || field.offset_bytes % field.alignment_bytes != 0
                || (*index > 0 && field.offset_bytes < tag)
        })
        .map(|(_, field)| format!("{} at {}", field.name, field.offset_bytes))
        .collect()
}

/// The registry writes `Either<Bool,I8>` for `Either<BOOL, I8>`.
fn same_name(registry: &str, source: &str) -> bool {
    let plain = |name: &str| name.replace(' ', "").to_lowercase();
    plain(registry) == plain(source)
}

/// The struct types for which each function reserves memory.
fn reserved<'c>(context: &'c Context, ir: &str) -> BTreeMap<String, Vec<StructType<'c>>> {
    let buffer = MemoryBuffer::create_from_memory_range_copy(ir.as_bytes(), "p");
    let module = context.create_module_from_ir(buffer).expect("parse IR");
    let mut found: BTreeMap<String, Vec<StructType>> = BTreeMap::new();
    for function in module.get_functions() {
        let name = function.get_name().to_string_lossy().into_owned();
        for block in function.get_basic_blocks() {
            let mut next = block.get_first_instruction();
            while let Some(instruction) = next {
                if let Some(ty) = reserved_struct(instruction) {
                    found.entry(name.clone()).or_default().push(ty);
                }
                next = instruction.get_next_instruction();
            }
        }
    }
    found
}

fn reserved_struct(instruction: InstructionValue) -> Option<StructType> {
    if instruction.get_opcode() != InstructionOpcode::Alloca {
        return None;
    }
    match instruction.get_allocated_type().ok()? {
        BasicTypeEnum::StructType(ty) => Some(ty),
        _ => None,
    }
}

#[test]
fn layout_engine_and_llvm_agree_on_every_struct() {
    let (source, structs, enums) = program();
    let types = registry(&source);
    let dir = std::env::temp_dir().join(format!("ldx_o1_layouts_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    std::fs::write(dir.join("p.ldx"), &source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "p.ldx", "-o", "p", "--emit-ir"])
        .current_dir(&dir)
        .output()
        .expect("start compiler");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
    let ir = std::fs::read_to_string(dir.join("p.ll")).expect("read IR");
    let _ = std::fs::remove_dir_all(&dir);
    let context = Context::create();
    let reserved = reserved(&context, &ir);
    let data = TargetData::create(X86_64_DATA_LAYOUT);
    let (mut seen_structs, mut seen_enums) = (0, 0);
    for (i, (a, _)) in TYPES.iter().enumerate() {
        for (j, (b, _)) in TYPES.iter().enumerate() {
            let engine = plain_layout(&types, &format!("S{i}x{j}"));
            let made = &reserved[&format!("s{i}x{j}")];
            let differences = |engine: &StructLayout| {
                made.iter()
                    .filter(|ty| ty.count_fields() == 3)
                    .map(|ty| plain_differences(&data, *ty, engine))
                    .min_by_key(Vec::len)
                    .expect("a struct is reserved")
            };
            assert_eq!(differences(&engine), [""; 0], "{a}, {b}: {made:?}");
            // The control: one wrong offset is found.
            let mut wrong = engine.clone();
            wrong.fields[2].offset_bytes += 1;
            assert_eq!(differences(&wrong).len(), 1);
            seen_structs += 1;
            if j < i {
                continue;
            }
            let name = format!("Either<{a}, {b}>");
            let instance = (0..)
                .map_while(|id| types.get_struct_layout(StructLayoutId(id)))
                .find(|layout| same_name(&layout.name, &name))
                .expect(&name);
            let engine = LayoutEngine::native(&types).tagged_layout(instance);
            let engine = engine.expect("layout");
            let size = engine.total_size_bytes as u64;
            let made = &reserved[&format!("e{i}x{j}")];
            assert!(
                made.iter().any(|ty| data.get_abi_size(ty) == size),
                "{name}: {size} / {made:?}"
            );
            assert_eq!(tagged_differences(size, &engine), [""; 0], "{name}");
            let mut wrong = engine.clone();
            let last = wrong.fields.len() - 1;
            wrong.fields[last].offset_bytes = engine.total_size_bytes;
            assert_eq!(tagged_differences(size, &wrong).len(), 1);
            seen_enums += 1;
        }
    }
    assert_eq!((seen_structs, seen_enums), (structs, enums));
}
