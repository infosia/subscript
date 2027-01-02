//! §68 step 1: every accepted corpus program lowers to verified LIR.

// This target uses only part of the shared corpus helpers.
#[path = "lir/collection_poll.rs"]
mod collection_poll;
#[path = "lir/const_global_narrowing.rs"]
mod const_global_narrowing;
#[allow(dead_code)]
mod corpus;
#[path = "lir/foreign_storage.rs"]
mod foreign_storage;
#[path = "support/lir_facts.rs"]
mod lir_facts;
#[path = "lir/local_lambda_self_call.rs"]
mod local_lambda_self_call;
#[path = "support/native_fixture.rs"]
mod native_fixture;
#[path = "lir/nullable_string_alias.rs"]
mod nullable_string_alias;
#[path = "lir/optional_parameter.rs"]
mod optional_parameter;
#[path = "support/pool.rs"]
mod pool;
#[path = "lir/promise_race.rs"]
mod promise_race;
#[path = "lir/reload_raise.rs"]
mod reload_raise;
#[path = "lir/snapshot.rs"]
mod snapshot;
#[path = "lir/verifier.rs"]
mod verifier;
// This target uses only part of the shared trap helpers.
#[allow(dead_code)]
#[path = "support/trap_corpus.rs"]
mod trap_corpus;

use corpus::check_program;
use subscript_codegen::interpreter::interpret;
use subscript_codegen::lir::{lower_module, verify_module};
use subscript_codegen::run_jit_with_memory_accounting_and_native_libraries;
use subscript_codegen::{run_jit, run_jit_with_memory_accounting};
use subscript_compiler::lir::{
    self as lir, BlockId, ForOfKind, InstructionKind, IteratorBoundKind, Module, Operand,
    Terminator, TrapKind, ValueType,
};
use subscript_compiler::lir_text::print_module;
use subscript_compiler::SourceFile;
use subscript_compiler::Type;

use snapshot::print_snapshot_module;

const MARK_TRACE_MODULE_CHILD: &str = "SUBSCRIPT_MARK_TRACE_MODULE_CHILD";

fn lower_entry(accept: &std::path::Path, id: &str) -> Module {
    let sources = corpus::entry_sources(accept, id);
    let hir = check_program(&sources)
        .unwrap_or_else(|diagnostics| panic!("{id}: checker rejected: {diagnostics:?}"));
    lower_module(&hir).unwrap_or_else(|error| panic!("{id}: lower failed: {error}"))
}

#[test]
fn s68_interpreter_saturates_float_to_integer_casts() {
    let accept = corpus::corpus_accept();
    let id = "a167-saturating-float-casts";
    let module = lower_entry(&accept, id);
    let output = interpret(&module).expect("a167 interpreter run");
    assert_eq!(output, corpus::golden_bytes(&accept, id), "{id}");
}

#[test]
fn nullable_boundary_boxes_copy_values_and_keep_narrowed_places() {
    let sources = [
        SourceFile::ambient(
            "box.generated.d.ts",
            r#"
// @subscript-c-header include="box.h"
declare class Pair {
  left: i32;
  right: i32;
  constructor(left: i32, right: i32);
}
"#,
        ),
        SourceFile::new(
            "box.ts",
            r#"
class Holder {
  value: Pair | null;
  constructor(value: Pair | null) {
    this.value = value;
  }
}

export function main(): void {
  const source: Pair = new Pair(1, 2);
  const first: Holder = new Holder(source);
  const second: Holder = new Holder(source);
  const empty: Holder = new Holder(null);
  const alias: Pair | null = first.value;
  if (first.value !== null && second.value !== null) {
    const snapshot: Pair = first.value;
    first.value.left = 9;
    Context.collect();
    print(`member:${snapshot.left}:${second.value.left}:${first.value.left}`);
    if (alias !== null) {
      print(`alias:${alias.left}`);
    }
  }
  if (empty.value === null) {
    print("null");
  }

  const local: Pair | null = source;
  if (local !== null) {
    local.left = 11;
    print(`local:${local.left}:${source.left}`);
  }

  const values: (Pair | null)[] = [source, null];
  const element: Pair | null = values[0];
  if (element !== null) {
    const elementCopy: Pair = element;
    element.right = 7;
    print(`element:${elementCopy.right}:${element.right}`);
  }
}
"#,
        ),
    ];
    let hir = check_program(&sources).expect("nullable boundary box source checks");
    let mut module = lower_module(&hir).expect("nullable boundary box source lowers");
    let output = b"member:1:1:9\nalias:9\nnull\nlocal:11:1\nelement:2:7\n";
    assert_eq!(interpret(&module).expect("box LIR interprets"), output);
    assert_eq!(
        run_jit(&sources).expect("box source runs in the JIT"),
        output
    );

    let box_instruction = module
        .functions
        .iter_mut()
        .flat_map(|function| &mut function.blocks)
        .flat_map(|block| &mut block.instructions)
        .find(|instruction| matches!(instruction.kind, InstructionKind::BoxValue { .. }))
        .expect("source lowers a nullable boundary box");
    box_instruction.kind = InstructionKind::Coerce;
    let errors = verify_module(&module).expect_err("address-free Coerce must be rejected");
    assert!(
        errors.iter().any(|error| error
            .message
            .contains("implicit coercion signature is invalid")),
        "{errors:?}"
    );
}

#[test]
fn async_start_array_growth_matches_all_three_witnesses() {
    let sources = corpus::entry_sources(
        &corpus::corpus_accept(),
        "a186-async-start-array-invalidation",
    );
    let hir = check_program(&sources).expect("array growth checks");
    let module = lower_module(&hir).expect("array growth lowers");
    let expected = b"a0=5 len=66 last=163\nv=5\n";
    let outputs = [
        interpret(&module).expect("array growth interprets"),
        run_jit(&sources).expect("array growth runs in JIT"),
        subscript_codegen::run_c_aot(&sources).expect("array growth runs in C"),
    ];
    for output in outputs {
        assert_eq!(output, expected);
    }
}

#[test]
fn emitted_coroutine_clears_completed_child_slots() {
    let sources = [SourceFile::new(
        "clear-async-child.ts",
        r#"
async function child(): Promise<i32> {
  await Context.suspend();
  return 1;
}

export async function main(): Promise<void> {
  await child();
  const held: Promise<i32> = child();
  await held;
}
"#,
    )];
    let hir = check_program(&sources).expect("hand-built async module");
    let source = subscript_codegen::emit_c(&hir)
        .expect("hand-built async C emission")
        .source;

    // §94.1 rules 2 and 3: an await registers and returns, so a child slot
    // is cleared on exactly one path, the scheduled resume. There is no
    // inline completion path to clear a second time.
    assert_eq!(
        source.matches("_child = NULL;").count(),
        2,
        "each child member is cleared once, on its resume path"
    );
    assert_eq!(source.matches("frame->b0_child = NULL;").count(), 1);
    assert_eq!(source.matches("frame->b1_child = NULL;").count(), 1);
    // The suspension registers the caller and returns; it never resumes the
    // child it created.
    for (block, suffix) in [("b0", "_owned"), ("b1", "")] {
        let register =
            format!("subscript_rt_async_await{suffix}(ctx, frame, frame->{block}_child, ");
        assert_eq!(
            source.matches(register.as_str()).count(),
            1,
            "{block} registers exactly one continuation"
        );
    }
    for block in ["b0", "b1"] {
        assert_eq!(
            source
                .matches(&format!(
                    "subscript_rt_async_release(ctx, frame->{block}_child"
                ))
                .count(),
            1
        );
    }
    let release = source
        .find("subscript_rt_async_release(ctx, frame->b0_child")
        .expect("direct async call releases its child");
    let clear = source[release..]
        .find("frame->b0_child = NULL;")
        .expect("direct async call clears its released child");
    assert!(clear > 0);
}

#[test]
fn mark_trace_environment_reports_a_hand_built_module() {
    if std::env::var_os(MARK_TRACE_MODULE_CHILD).is_some() {
        let sources = [SourceFile::new(
            "mark-trace.ts",
            r#"
class Leaf {
  text: string;
  constructor(text: string) {
    this.text = text;
  }
}

let leaf: Leaf | null = null;

export function main(): void {
  leaf = new Leaf("trace");
  Context.collect();
  if (leaf !== null) {
    print(leaf.text);
    Context.free(leaf);
    leaf = null;
  }
}
"#,
        )];
        let (output, _) =
            run_jit_with_memory_accounting(&sources, false).expect("hand-built trace module");
        assert_eq!(output, b"trace\n");
        return;
    }

    let output =
        std::process::Command::new(std::env::current_exe().expect("LIR test executable path"))
            .args([
                "--exact",
                "mark_trace_environment_reports_a_hand_built_module",
                "--nocapture",
            ])
            .env(MARK_TRACE_MODULE_CHILD, "1")
            .env("SUBSCRIPT_MARK_TRACE", "all")
            .output()
            .expect("mark trace module child process");

    assert!(output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("mark trace stderr is UTF-8");
    assert!(stderr.contains("source=root set=roots"), "{stderr}");
    assert!(stderr.contains("source=payload class_id="), "{stderr}");
    assert!(stderr.contains("word=0 value=0x"), "{stderr}");
}

#[test]
fn counted_store_verifier_reports_a_missing_retain() {
    let pos = subscript_compiler::diag::Pos::new("counted-store.ts", 1, 1);
    let handle = Type::AsyncHandle(Box::new(Type::I32));
    let owner_type = ValueType::Data(handle.clone());
    let module = Module {
        host_entries: Vec::new(),
        entry: None,
        async_roots: Vec::new(),
        classes: Vec::new(),
        enums: Vec::new(),
        string_aliases: Vec::new(),
        globals: Vec::new(),
        foreign_functions: Vec::new(),
        functions: vec![lir::Function {
            position_source: subscript_compiler::hir::PositionSource::Own,
            symbol: None,
            lambda_group: None,
            default_owner: None,
            is_default: false,
            id: lir::FunctionId(0),
            source_name: "violating_store".to_string(),
            kind: lir::FunctionKind::Free,
            exported: false,
            is_generator: false,
            is_async: false,
            creation_traps: Vec::new(),
            host_entry_traps: None,
            can_raise: false,
            parameters: vec![lir::Parameter {
                storage: Some(lir::LocalId(0)),
                value: lir::ValueId(0),
                source_name: "source".to_string(),
                kind: lir::ParameterKind::Explicit,
                pos: pos.clone(),
            }],
            return_type: Type::Void,
            locals: vec![
                lir::Local {
                    id: lir::LocalId(0),
                    source_name: "source".to_string(),
                    ty: owner_type.clone(),
                    storage: lir::LocalStorageClass::Activation,
                    mutable: true,
                    pos: pos.clone(),
                },
                lir::Local {
                    id: lir::LocalId(1),
                    source_name: "copy".to_string(),
                    ty: owner_type.clone(),
                    storage: lir::LocalStorageClass::Activation,
                    mutable: true,
                    pos: pos.clone(),
                },
            ],
            values: vec![
                lir::Value {
                    id: lir::ValueId(0),
                    ty: owner_type.clone(),
                    fresh_owner: false,
                    source_name: Some("source".to_string()),
                },
                lir::Value {
                    id: lir::ValueId(1),
                    ty: owner_type,
                    fresh_owner: false,
                    source_name: None,
                },
            ],
            liveness: lir::Liveness::default(),
            blocks: vec![lir::BasicBlock {
                id: lir::BlockId(0),
                source_name: Some("entry".to_string()),
                parameters: Vec::new(),
                instructions: vec![
                    lir::Instruction {
                        count_action: None,
                        result: Some(lir::ValueId(1)),
                        kind: lir::InstructionKind::LoadLocal(lir::LocalId(0)),
                        operands: Vec::new(),
                        invalidates: Vec::new(),
                        traps: Vec::new(),
                        pos: pos.clone(),
                    },
                    lir::Instruction {
                        count_action: None,
                        result: None,
                        kind: lir::InstructionKind::StoreLocal(lir::LocalId(1)),
                        operands: vec![lir::Operand::Value(lir::ValueId(1))],
                        invalidates: Vec::new(),
                        traps: Vec::new(),
                        pos: pos.clone(),
                    },
                ],
                terminator: lir::Terminator::Return {
                    value: None,
                    pos: pos.clone(),
                },
            }],
            entry: lir::BlockId(0),
            pos,
        }],
        worker_entries: Vec::new(),
        intrinsic_operations: Vec::new(),
        initializer: None,
    };

    let errors = verify_module(&module).expect_err("the counted copy has no retain");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "function 0 (`violating_store`): block 0 instruction 1 stores counted operand 0 (value 1) without a fresh single-use owner or a preceding retain"
    );
}

#[test]
fn counted_store_corpus_matches_the_interpreter() {
    let accept = corpus::corpus_accept();
    for id in ["a161-counted-handle-stores", "a162-async-copy-sites"] {
        let expected_live_bytes = match id {
            "a161-counted-handle-stores" => 24,
            "a162-async-copy-sites" => 0,
            _ => unreachable!(),
        };
        let module = lower_entry(&accept, id);
        let output = interpret(&module)
            .unwrap_or_else(|error| panic!("{id}: {error}\n{}", print_module(&module)));
        assert_eq!(output, corpus::golden_bytes(&accept, id), "{id}");
        let sources = corpus::entry_sources(&accept, id);
        let (output, accounting) = run_jit_with_memory_accounting(&sources, false)
            .unwrap_or_else(|error| panic!("{id}: dev JIT failed: {error}"));
        assert_eq!(output, corpus::golden_bytes(&accept, id), "{id}");
        assert_eq!(accounting.live_bytes, expected_live_bytes, "{id}");
        eprintln!(
            "{id}: live_bytes={} reserved_bytes={}",
            accounting.live_bytes, accounting.reserved_bytes
        );
    }
}

#[test]
fn a163_accounts_for_nullable_boundary_boxes() {
    let Some(fixture) = native_fixture::fixture() else {
        println!("a163_accounts_for_nullable_boundary_boxes: skipped: interop fixture excluded here (compiler.md §11c)");
        return;
    };
    let accept = corpus::corpus_accept();
    let id = "a163-address-taken-activation";
    let sources = corpus::entry_sources(&accept, id);
    let (output, accounting) =
        run_jit_with_memory_accounting_and_native_libraries(&sources, &[fixture.library()], false)
            .unwrap_or_else(|error| panic!("{id}: dev JIT failed: {error}"));
    assert_eq!(output, corpus::golden_bytes(&accept, id), "{id}");
    // Six uncounted array headers each add eight payload bytes (§171).
    // The copy-back keeps a string view that C does not write (§187 rule
    // 7), so none of the 70 calls allocates a string.
    assert_eq!(accounting.live_bytes, 1625, "{id}");
    eprintln!(
        "{id}: live_bytes={} reserved_bytes={}",
        accounting.live_bytes, accounting.reserved_bytes
    );
}

#[test]
fn a169_chain_link_boxes_the_complete_extension() {
    let accept = corpus::corpus_accept();
    let module = lower_entry(&accept, "a169-managed-boundary-box");
    let extension = module
        .classes
        .iter()
        .find(|class| class.source_name == "SubChainExtA")
        .expect("SubChainExtA class")
        .id;
    let boxes = module
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions)
        .filter(|instruction| {
            matches!(
                instruction.kind,
                InstructionKind::BoxEmbeddedHeader { payload } if payload == extension
            )
        })
        .count();
    assert_eq!(boxes, 2, "a169 boxes its tail and head extensions");
}

#[test]
fn embedded_boundary_header_constructor_boxes_the_complete_extension() {
    let sources = [
        SourceFile::ambient(
            "embedded-header.generated.d.ts",
            r#"
// @subscript-c-header include="embedded-header.h"
declare enum HeaderKind {
  TICK = 1,
  LIMIT = 2,
}
declare class Header {
  kind: HeaderKind;
  next: Header | null;
  constructor(kind: HeaderKind, next: Header | null);
}
declare class Limit {
  header: Header;
  maximum: u32;
  constructor(header: Header, maximum: u32);
}
declare class Tick {
  header: Header;
  count: u32;
  constructor(header: Header, count: u32);
}
"#,
        ),
        SourceFile::new(
            "embedded-header.ts",
            r#"
export function main(): void {
  const limit: Limit = new Limit(new Header(HeaderKind.LIMIT, null), 3);
  const links: (Header | null)[] = [];
  links.push(limit.header);
  links.fill(limit.header);
  links.unshift(limit.header);
  const tick: Tick = new Tick(
    new Header(HeaderKind.TICK, limit.header),
    2,
  );
  print(`${tick.count}`);
}
"#,
        ),
    ];
    let hir = check_program(&sources).expect("embedded-header shape checks clean");
    let lir = lower_module(&hir).expect("embedded-header shape lowers to LIR");
    verify_module(&lir).expect("embedded-header LIR verifies");
    assert_eq!(
        interpret(&lir).expect("embedded-header box interprets"),
        b"2\n"
    );
    let header = lir
        .classes
        .iter()
        .find(|class| class.source_name == "Header")
        .expect("Header class")
        .id;
    let limit = lir
        .classes
        .iter()
        .find(|class| class.source_name == "Limit")
        .expect("Limit class")
        .id;
    let tick = lir
        .classes
        .iter()
        .find(|class| class.source_name == "Tick")
        .expect("Tick class")
        .id;
    let result_ty = lir
        .functions
        .iter()
        .find_map(|function| {
            let instruction = function
                .blocks
                .iter()
                .flat_map(|block| &block.instructions)
                .find(|instruction| {
                    matches!(
                        instruction.kind,
                        InstructionKind::BoxEmbeddedHeader { payload } if payload == limit
                    )
                })?;
            let result = instruction.result?;
            function
                .values
                .get(result.0 as usize)
                .map(|value| &value.ty)
        })
        .expect("the embedded Header store boxes Limit");
    assert_eq!(
        result_ty,
        &subscript_compiler::lir::ValueType::Data(Type::Nullable(
            Box::new(Type::Class(header)),
            subscript_compiler::Absence::Null
        ))
    );
    let findings = lir_facts::dropped_facts(&hir, &lir);
    assert!(
        findings.is_empty(),
        "embedded header lost an execution fact:\n{}",
        findings.join("\n")
    );

    let mut invalid = lir.clone();
    let mut changed = false;
    for function in &mut invalid.functions {
        for instruction in function
            .blocks
            .iter_mut()
            .flat_map(|block| &mut block.instructions)
        {
            if matches!(
                instruction.kind,
                InstructionKind::BoxEmbeddedHeader { payload } if payload == limit
            ) {
                let result = instruction.result.expect("embedded box result");
                function.values[result.0 as usize].ty = ValueType::Data(Type::Nullable(
                    Box::new(Type::Class(tick)),
                    subscript_compiler::Absence::Null,
                ));
                changed = true;
                break;
            }
        }
        if changed {
            break;
        }
    }
    assert!(changed, "embedded Header store has a box instruction");
    let errors = verify_module(&invalid).expect_err("extension without the result header rejects");
    assert!(
        errors.iter().any(|error| error
            .message
            .contains("boundary value box signature is invalid")),
        "{errors:?}"
    );
}

#[test]
fn suspension_capstone_reaches_its_declared_native_boundary() {
    let accept = corpus::corpus_accept();
    let id = "a149-suspension-state";
    let module = lower_entry(&accept, id);
    let error = interpret(&module).expect_err("a149 requires the native fixture");
    assert!(error
        .to_string()
        .contains("subDeviceCreate requires a native library"));
    let golden = corpus::golden_bytes(&accept, id);
    assert!(golden.starts_with(error.output()));
    assert!(String::from_utf8_lossy(error.output()).ends_with("machinery:from-bytes=1,2\n"));
}

fn successors(terminator: &Terminator) -> Vec<BlockId> {
    match terminator {
        Terminator::Branch(target) => vec![target.block],
        Terminator::ConditionalBranch {
            then_target,
            else_target,
            ..
        } => vec![then_target.block, else_target.block],
        Terminator::Switch { arms, default, .. } => arms
            .iter()
            .map(|arm| arm.target.block)
            .chain(std::iter::once(default.block))
            .collect(),
        Terminator::Suspend { successor, .. } => vec![*successor],
        Terminator::Return { .. } | Terminator::Unreachable { .. } | Terminator::Trap(_) => {
            Vec::new()
        }
    }
}

#[test]
fn every_corpus_entry_lowers_to_verified_lir() {
    let accept = corpus::corpus_accept();
    let entries = corpus::entry_ids(&accept);
    assert!(!entries.is_empty(), "accept corpus is empty");

    let mut verified_functions = 0_usize;
    let mut instruction_count = 0_usize;
    let mut local_traffic = 0_usize;
    let mut local_count = 0_usize;
    let mut block_parameters = 0_usize;
    let mut coroutine_functions = 0_usize;
    let mut coroutine_local_after_resume = 0_usize;
    let mut checked_index_addresses = 0_usize;
    let mut coroutine_creation_allocations = 0_usize;
    for id in &entries {
        let lir = lower_entry(&accept, id);
        verify_module(&lir).unwrap_or_else(|errors| {
            panic!(
                "{id}: verifier failed:\n{}",
                errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        });
        verified_functions += lir.functions.len();
        for function in &lir.functions {
            local_count += function.locals.len();
            block_parameters += function
                .blocks
                .iter()
                .map(|block| block.parameters.len())
                .sum::<usize>();
            for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
                instruction_count += 1;
                if matches!(
                    instruction.kind,
                    InstructionKind::LoadLocal(_)
                        | InstructionKind::StoreLocal(_)
                        | InstructionKind::AddressOfLocal(_)
                ) {
                    local_traffic += 1;
                }
                if matches!(
                    instruction.kind,
                    InstructionKind::AddressOfIndex { checked: true }
                ) {
                    checked_index_addresses += 1;
                    assert!(
                        instruction.traps.iter().any(|trap| matches!(
                            trap.kind,
                            TrapKind::IndexRead | TrapKind::IndexWrite
                        )),
                        "{id}: checked AddressOfIndex at {} carries no index trap",
                        instruction.pos
                    );
                }
            }
            if function.is_generator || function.is_async {
                assert!(
                    matches!(
                        function.creation_traps.as_slice(),
                        [trap] if trap.kind == TrapKind::Allocation
                    ),
                    "{id}: coroutine `{}` does not carry exactly one creation Allocation trap: {:?}",
                    function.source_name,
                    function.creation_traps
                );
                coroutine_creation_allocations += 1;
            } else {
                assert!(
                    function.creation_traps.is_empty(),
                    "{id}: ordinary function `{}` carries creation traps",
                    function.source_name
                );
            }
            let resume_blocks = function
                .blocks
                .iter()
                .filter(|block| {
                    block
                        .source_name
                        .as_deref()
                        .is_some_and(|name| name.contains("resume"))
                })
                .map(|block| block.id)
                .collect::<Vec<_>>();
            if !resume_blocks.is_empty() {
                coroutine_functions += 1;
                let mut pending = resume_blocks;
                let mut seen = std::collections::BTreeSet::new();
                let mut reads_local = false;
                while let Some(block) = pending.pop() {
                    if !seen.insert(block) {
                        continue;
                    }
                    let Some(block) = function.blocks.get(block.0 as usize) else {
                        continue;
                    };
                    reads_local |= block.instructions.iter().any(|instruction| {
                        matches!(instruction.kind, InstructionKind::LoadLocal(_))
                    });
                    pending.extend(successors(&block.terminator));
                }
                coroutine_local_after_resume += usize::from(reads_local);
            }
        }
    }

    eprintln!(
        "verified {} LIR functions from {} corpus entries",
        verified_functions,
        entries.len()
    );
    eprintln!(
        "storage metrics: instructions={instruction_count}, local_traffic={local_traffic}, locals={local_count}, block_parameters={block_parameters}, coroutine_functions={coroutine_functions}, coroutine_local_after_resume={coroutine_local_after_resume}, coroutine_creation_allocations={coroutine_creation_allocations}, missing_coroutine_creation_allocations=0, checked_index_addresses={checked_index_addresses}, checked_index_addresses_without_traps=0"
    );
}

fn lower_source(name: &str, source: &str) -> Module {
    let hir = check_program(&[SourceFile::new(name, source)]).expect("source checks clean");
    lower_module(&hir).expect("source lowers to LIR")
}

fn unrolled_block_count(module: &Module) -> usize {
    module
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .filter(|block| {
            block
                .source_name
                .as_deref()
                .is_some_and(|name| name.starts_with("for.unrolled.") && !name.ends_with("unused"))
        })
        .count()
}

#[test]
fn constant_four_trip_loop_unrolls_and_interprets() {
    let module = lower_source(
        "unroll-four.ts",
        "export function main(): void {\n  let total: i32 = 0;\n  for (let i: i32 = 0; i < 4; i += 1) {\n    total += i;\n  }\n  print(`${total}`);\n}\n",
    );
    assert_eq!(unrolled_block_count(&module), 4);
    verify_module(&module).expect("unrolled LIR verifies");
    assert_eq!(interpret(&module).expect("unrolled LIR interprets"), b"6\n");
}

#[test]
fn unroller_handles_small_counts_inclusive_bounds_and_wide_steps() {
    for (name, condition, step, expected_blocks, expected_output) in [
        ("one", "i < 1", "i += 1", 1, b"0\n".as_slice()),
        ("two", "i < 2", "i += 1", 2, b"1\n".as_slice()),
        ("inclusive", "i <= 7", "i += 1", 8, b"28\n".as_slice()),
        ("wide-step", "i < 8", "i += 2", 4, b"12\n".as_slice()),
    ] {
        let source = format!(
            "export function main(): void {{\n  let total: i32 = 0;\n  for (let i: i32 = 0; {condition}; {step}) {{ total += i; }}\n  print(`${{total}}`);\n}}\n"
        );
        let module = lower_source(&format!("unroll-{name}.ts"), &source);
        assert_eq!(unrolled_block_count(&module), expected_blocks, "{name}");
        verify_module(&module).unwrap_or_else(|errors| panic!("{name}: {errors:?}"));
        assert_eq!(
            interpret(&module).unwrap_or_else(|error| panic!("{name}: {error}")),
            expected_output,
            "{name}"
        );
    }
}

#[test]
fn unroller_declines_trip_body_and_trap_limits() {
    let nine_trips = lower_source(
        "unroll-nine.ts",
        "export function main(): void {\n  let total: i32 = 0;\n  for (let i: i32 = 0; i < 9; i += 1) { total += i; }\n  print(`${total}`);\n}\n",
    );
    assert_eq!(unrolled_block_count(&nine_trips), 0);

    let large_body = lower_source(
        "unroll-large.ts",
        "export function main(): void {\n  let total: i32 = 0;\n  for (let i: i32 = 0; i < 4; i += 1) {\n    total += i; total += i; total += i; total += i;\n    total += i; total += i; total += i; total += i;\n    total += i; total += i; total += i; total += i;\n    total += i; total += i; total += i; total += i;\n  }\n  print(`${total}`);\n}\n",
    );
    assert_eq!(unrolled_block_count(&large_body), 0);

    let trap_source = "export function main(): void {\n  let total: i32 = 0;\n  for (let i: i32 = 0; i < 4; i += 1) { total += 12 / (i + 1); }\n  print(`${total}`);\n}\n";
    let hir = check_program(&[SourceFile::new("unroll-trap.ts", trap_source)])
        .expect("trap loop checks clean");
    let trap_body = lower_module(&hir).expect("trap loop lowers");
    assert_eq!(unrolled_block_count(&trap_body), 0);
    assert!(
        lir_facts::dropped_facts(&hir, &trap_body).is_empty(),
        "declined trap loop keeps the exact HIR/LIR fact multiset"
    );
}

#[test]
fn a22_inner_loop_unrolls_four_times() {
    let accept = corpus::corpus_accept();
    let module = lower_entry(&accept, "a22-matrix-propagation");
    let multiply = module
        .functions
        .iter()
        .find(|function| function.source_name == "multiply")
        .expect("a22 has multiply");
    assert_eq!(
        multiply
            .blocks
            .iter()
            .filter(|block| block
                .source_name
                .as_deref()
                .is_some_and(|name| name.starts_with("for.unrolled.")))
            .count(),
        4
    );
}

#[test]
fn coroutine_and_measurement_lir_text_matches_goldens() {
    let accept = corpus::corpus_accept();
    let mut actual = String::new();
    for id in corpus::entry_ids(&accept) {
        if matches!(
            id.as_str(),
            "a161-counted-handle-stores"
                | "a162-async-copy-sites"
                | "a166-resume-parameter-interference"
                | "a180-for-of-generator-only"
                | "a181-operation-in-every-owner"
        ) {
            // These entries stay out of the text record. Each one has
            // dedicated ownership, verifier, interpreter, and
            // tier-differential assertions above.
            continue;
        }
        // compiler.md §124: this entry has a dedicated origin assertion.
        if id == "a276-generator-result-narrowing" {
            continue;
        }
        let lir = lower_entry(&accept, &id);
        if lir
            .functions
            .iter()
            .any(|function| function.is_generator || function.is_async)
            || matches!(
                id.as_str(),
                "a145-emitted-identifiers"
                    | "a147-switch-body-scope"
                    | "a148-switch-using-scope"
                    | "a149-suspension-state"
                    | "a150-receiver-address-invalidation"
                    | "a151-lambda-env-outlives-block"
                    | "a171-static-array-callbacks"
                    | "a474-c-array-parameter-storage"
                    | "a485-call-through-constraint-type"
            )
        {
            actual.push_str("===== ");
            actual.push_str(&id);
            actual.push_str(" =====\n");
            actual.push_str(&print_snapshot_module(&lir));
        }
    }
    if std::env::var_os("SUBSCRIPT_CAPTURE_LIR_GOLDENS").is_some() {
        std::fs::write(
            std::env::temp_dir().join("subscript-lir-goldens.txt"),
            actual,
        )
        .expect("write captured LIR text");
        return;
    }
    let golden_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lir-goldens/corpus.txt");
    let expected = std::fs::read_to_string(&golden_path)
        .unwrap_or_else(|error| panic!("read {}: {error}", golden_path.display()));
    if actual != expected {
        let line = actual
            .lines()
            .zip(expected.lines())
            .position(|(actual, expected)| actual != expected)
            .map_or_else(
                || actual.lines().count().min(expected.lines().count()) + 1,
                |index| index + 1,
            );
        panic!(
            "LIR text golden differs at line {line} (actual {} bytes, expected {} bytes); rerun with SUBSCRIPT_CAPTURE_LIR_GOLDENS=1 to inspect",
            actual.len(),
            expected.len()
        );
    }
}

#[test]
fn place_bases_keep_their_own_trap_sites() {
    let lir = lower_source(
        "place-chain.ts",
        r#"
@ValueType class V { x: i32; constructor(x: i32) { this.x = x; } }
function idx(): i32 { return 5; }
export function main(): void {
  const a: V[] = [new V(1), new V(2)];
  a[idx()].x = 9;
}
function read(): i32 {
  const a: V[] = [new V(1), new V(2)];
  return a[idx()].x;
}
"#,
    );
    verify_module(&lir).expect("place-chain LIR verifies");
    let sites = lir
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions)
        .filter(|instruction| {
            matches!(
                instruction.kind,
                InstructionKind::AddressOfIndex { checked: true }
            )
        })
        .map(|instruction| {
            instruction
                .traps
                .iter()
                .map(|trap| trap.kind.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert_eq!(sites.len(), 2, "one checked place-base index per function");
    assert!(sites.iter().all(|traps| {
        traps.contains(&TrapKind::IndexRead) && traps.contains(&TrapKind::DevOnlyLifetime(0))
    }));
}

#[test]
fn value_class_array_receiver_signature_ignores_address_provenance() {
    let lir = lower_source(
        "array-receiver.ts",
        r#"
@ValueType class Cell { v: i32 = 0; bump(): void { this.v = this.v + 1; } }
export function main(): void {
  const a: Cell[] = [new Cell()];
  a[0].bump();
  print(`${a[0].v}`);
}
"#,
    );
    verify_module(&lir).expect("array-element value receiver verifies");
}

#[test]
fn value_class_rvalue_receivers_materialize_temporary_addresses() {
    let lir = lower_source(
        "rvalue-receiver.ts",
        r#"
@ValueType class V { x: i32 = 0; get(): i32 { return this.x; } }
function mk(): V { return new V(); }
export function main(): void {
  const a: V = new V();
  const b: V = new V();
  print(`${mk().get()}`);
  print(`${(true ? a : b).get()}`);
}
"#,
    );
    verify_module(&lir).expect("rvalue receiver LIR verifies");
    let temporary_addresses = lir
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions)
        .filter(|instruction| instruction.kind == InstructionKind::AddressOfValue)
        .count();
    assert_eq!(temporary_addresses, 2);
}

#[test]
fn async_binding_crosses_resume_as_an_ssa_value() {
    let accept = corpus::corpus_accept();
    let lir = lower_entry(&accept, "a139-using-async");
    let main = lir
        .functions
        .iter()
        .find(|function| function.source_name == "main")
        .expect("a139 main function");
    assert!(main.locals.is_empty());
    assert!(main
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .all(|instruction| !matches!(
            instruction.kind,
            InstructionKind::LoadLocal(_)
                | InstructionKind::StoreLocal(_)
                | InstructionKind::AddressOfLocal(_)
        )));
    let resource = main.blocks[0]
        .instructions
        .iter()
        .find_map(|instruction| {
            matches!(instruction.kind, InstructionKind::AllocateClass(_))
                .then_some(instruction.result)
                .flatten()
        })
        .expect("resource value");
    let resume = main
        .blocks
        .iter()
        .find(|block| block.source_name.as_deref() == Some("async.resume"))
        .expect("async resume block");
    let suspend = main
        .blocks
        .iter()
        .find_map(|block| match &block.terminator {
            Terminator::Suspend {
                successor,
                resume_value,
                arguments,
                ..
            } if *successor == resume.id => Some((resume_value, arguments)),
            _ => None,
        })
        .expect("suspend edge to async resume");
    let parameter_offset = usize::from(suspend.0.is_some());
    assert_eq!(
        suspend.1.len(),
        resume.parameters.len() - parameter_offset,
        "the frame is exactly the explicit suspension live-in arguments"
    );
    let resource_argument = suspend
        .1
        .iter()
        .position(|argument| argument == &Operand::Value(resource))
        .expect("resource is passed across the suspension");
    let resumed_resource = resume.parameters[parameter_offset + resource_argument];
    assert_ne!(
        resumed_resource, resource,
        "resume defines a fresh SSA value"
    );
    assert!(resume.instructions.iter().any(|instruction| {
        matches!(instruction.kind, InstructionKind::Call(_))
            && instruction
                .operands
                .contains(&Operand::Value(resumed_resource))
    }));
}

#[test]
fn started_handles_progress_independently_and_cache_aggregate_results() {
    let sources = [SourceFile::new(
        "started-handles.ts",
        r#"
@ValueType class Pair {
  x: f64;
  y: f64;
  constructor(x: f64, y: f64) { this.x = x; this.y = y; }
}
class Reader {
  async read(): Promise<Pair> {
    print("value:start");
    return new Pair(3, 4);
  }
}
async function leaf(id: i32): Promise<i32> {
  print(`leaf${id}:start`);
  await Context.suspend();
  print(`leaf${id}:mid`);
  await Context.suspend();
  print(`leaf${id}:end`);
  return id;
}
async function chain(id: i32): Promise<i32> {
  print(`chain${id}:start`);
  const value: i32 = await leaf(id);
  print(`chain${id}:end`);
  return value;
}
export async function main(): Promise<void> {
  const reader: Reader = new Reader();
  const value: Promise<Pair> = reader.read();
  print("value:held");
  Context.collect();
  const firstValue: Pair = await value;
  const cachedValue: Pair = await value;
  print(`value=${firstValue.x},${cachedValue.y}`);
  const first: Promise<i32> = chain(1);
  const second: Promise<i32> = chain(2);
  print("held");
  await Context.suspend();
  print("after-pump");
  const a: i32 = await first;
  const b: i32 = await second;
  print(`sum=${a + b}`);
}
"#,
    )];
    let hir = check_program(&sources).expect("started handles check");
    let module = lower_module(&hir).expect("started handles lower");
    // §94.1: both held chains progress together, and their order does not
    // depend on the holder's await order. Checkpoint 2 promotes the two
    // parked leaves before the parked holder, so `leaf1:mid leaf2:mid`
    // precede `after-pump`; the leaves park again, so their `end` lines
    // wait for checkpoint 3. The completed `value` handle survives an
    // explicit collection and answers both of its awaits from one cache.
    let expected = b"value:start\nvalue:held\nvalue=3,4\nchain1:start\nleaf1:start\nchain2:start\nleaf2:start\nheld\nleaf1:mid\nleaf2:mid\nafter-pump\nleaf1:end\nleaf2:end\nchain1:end\nchain2:end\nsum=3\n";
    assert_eq!(
        interpret(&module).expect("started handles interpret"),
        expected
    );
    assert_eq!(
        run_jit(&sources).expect("started handles run in JIT"),
        expected
    );
    assert_eq!(
        subscript_codegen::run_c_aot(&sources).expect("started handles run in C"),
        expected
    );
}

#[test]
fn array_for_of_carries_and_advances_traversal_state() {
    let accept = corpus::corpus_accept();
    let lir = lower_entry(&accept, "a77-for-of-containers");
    let main = lir
        .functions
        .iter()
        .find(|function| function.source_name == "main")
        .expect("a77 main function");
    let header = main
        .blocks
        .iter()
        .find(|block| {
            block.source_name.as_deref() == Some("for-of.cond")
                && block.instructions.iter().any(|instruction| {
                    instruction.operands.first().is_some_and(|operand| {
                        matches!(
                            operand,
                            Operand::Value(value)
                                if matches!(
                                    &main.values[value.0 as usize].ty,
                                    ValueType::Iterator(iterator)
                                        if iterator.kind == ForOfKind::ArrayValues
                                )
                        )
                    })
                })
        })
        .expect("array for-of header");
    let state_types = header
        .parameters
        .iter()
        .map(|value| &main.values[value.0 as usize].ty)
        .collect::<Vec<_>>();
    assert!(matches!(
        state_types.as_slice(),
        [
            ValueType::Iterator(_),
            ValueType::Data(Type::I32),
            ValueType::Data(Type::I32)
        ]
    ));
    let step = main
        .blocks
        .iter()
        .find(|block| {
            block.source_name.as_deref() == Some("for-of.step")
                && block
                    .instructions
                    .iter()
                    .any(|instruction| instruction.kind == InstructionKind::IteratorAdvance)
        })
        .expect("array for-of step");
    let advanced = step
        .instructions
        .iter()
        .find(|instruction| instruction.kind == InstructionKind::IteratorAdvance)
        .and_then(|instruction| instruction.result)
        .expect("advanced cursor value");
    let Terminator::Branch(back_edge) = &step.terminator else {
        panic!("array for-of step must end in a back edge");
    };
    assert_eq!(back_edge.block, header.id);
    assert!(back_edge.arguments.contains(&Operand::Value(advanced)));
    assert!(main
        .locals
        .iter()
        .all(|local| local.source_name != "<for-of cursor>"));
}

#[test]
fn a_parameter_default_evaluates_after_the_field_initializers() {
    // compiler.md §57.1 orders a construction: the explicit arguments
    // left to right, the field initializers in declaration order, then
    // the defaults of the absent arguments, with `this` bound to the
    // instance. One lowering serves every tier, so the interpreter
    // reads the order every tier runs.
    let module = lower_source(
        "construction-order.ts",
        "function argumentValue(): i32 {\n  print(\"arg\");\n  return 1;\n}\n\nfunction defaultValue(seen: i32): i32 {\n  print(\"default\");\n  return seen;\n}\n\nfunction initialValue(): i32 {\n  print(\"init\");\n  return 5;\n}\n\nclass Holder {\n  count: i32 = initialValue();\n  first: i32;\n  second: i32;\n\n  constructor(first: i32, second: i32 = defaultValue(this.count)) {\n    this.first = first;\n    this.second = second;\n  }\n}\n\nexport function main(): void {\n  const holder: Holder = new Holder(argumentValue());\n  print(`${holder.first} ${holder.second} ${holder.count}`);\n}\n",
    );
    verify_module(&module).expect("construction order LIR verifies");
    assert_eq!(
        interpret(&module).expect("construction order LIR interprets"),
        b"arg\ninit\ndefault\n1 5 5\n"
    );
}

#[test]
fn exception_exit_fact_check_rejects_a_missing_release() {
    let hir = check_program(&[SourceFile::new(
        "release.ts",
        include_str!("../../corpus/trap/t67-exception-exit-releases-its-handle.ts"),
    )])
    .expect("checks");
    let mut lir = lower_module(&hir).expect("lowers");
    assert!(lir_facts::dropped_facts(&hir, &lir).is_empty());
    let landing = lir
        .functions
        .iter_mut()
        .flat_map(|f| &mut f.blocks)
        .find(|block| {
            matches!(
                block.instructions.first().map(|i| &i.kind),
                Some(InstructionKind::ExceptionPark)
            ) && block
                .instructions
                .iter()
                .any(|i| matches!(i.kind, InstructionKind::AsyncHandleRelease))
        })
        .expect("release landing");
    landing
        .instructions
        .retain(|i| !matches!(i.kind, InstructionKind::AsyncHandleRelease));
    let findings = lir_facts::dropped_facts(&hir, &lir);
    assert!(
        findings.iter().any(
            |f| f.contains("exception edge releases 0 owned handles; lexical scopes require 1")
        ),
        "{findings:?}"
    );
}

#[test]
fn exception_exit_fact_check_rejects_an_extra_release() {
    let hir = check_program(&[SourceFile::new(
        "release.ts",
        include_str!("../../corpus/trap/t67-exception-exit-releases-its-handle.ts"),
    )])
    .expect("checks");
    let mut lir = lower_module(&hir).expect("lowers");
    assert!(lir_facts::dropped_facts(&hir, &lir).is_empty());
    let landing = lir
        .functions
        .iter_mut()
        .flat_map(|f| &mut f.blocks)
        .find(|block| {
            matches!(
                block.instructions.first().map(|i| &i.kind),
                Some(InstructionKind::ExceptionPark)
            ) && block
                .instructions
                .iter()
                .any(|i| matches!(i.kind, InstructionKind::AsyncHandleRelease))
        })
        .expect("release landing");
    let release = landing
        .instructions
        .iter()
        .position(|i| matches!(i.kind, InstructionKind::AsyncHandleRelease))
        .expect("release");
    landing
        .instructions
        .insert(release, landing.instructions[release].clone());
    let findings = lir_facts::dropped_facts(&hir, &lir);
    assert!(
        findings.iter().any(
            |f| f.contains("exception edge releases 2 owned handles; lexical scopes require 1")
        ),
        "{findings:?}"
    );
}

#[test]
fn generator_result_narrowing_has_a_local_origin() {
    use subscript_compiler::lir::{NarrowOrigin, TrapKind};
    let local = lower_entry(&corpus::corpus_accept(), "a276-generator-result-narrowing");
    let shared = lower_source("shared.ts", "class Cell { v: i32 = 7; } let g: Cell | null = new Cell(); export function main(): void { if (g !== null) { print(`${g.v}`); } }");
    for (module, origin) in [
        (local, NarrowOrigin::Local),
        (shared, NarrowOrigin::SharedRead),
    ] {
        let conversions: Vec<_> = module
            .functions
            .iter()
            .flat_map(|f| &f.blocks)
            .flat_map(|b| &b.instructions)
            .filter(|i| matches!(i.kind, InstructionKind::NarrowNonNull(_)))
            .collect();
        assert_eq!(conversions.len(), 1);
        assert_eq!(conversions[0].kind, InstructionKind::NarrowNonNull(origin));
        let guarded = conversions[0]
            .traps
            .iter()
            .any(|trap| trap.kind == TrapKind::SharedNullNarrowing);
        assert_eq!(guarded, origin == NarrowOrigin::SharedRead);
    }
}

#[test]
fn collected_tasks_trap_in_task_id_order() {
    let id = "t107-collected-task-order";
    let trap = trap_corpus::corpus_trap();
    let sources = trap_corpus::trap_sources(&trap, id);
    let hir = check_program(&sources).expect("collected task entry checks");
    let module = lower_module(&hir).expect("collected task entry lowers");
    let error = interpret(&module).expect_err("collection must trap");
    assert_eq!(error.output(), trap_corpus::trap_expected(&trap, id));
    let subscript_codegen::interpreter::InterpretError::Execution { source, .. } = error else {
        panic!("collection must preserve execution output");
    };
    let subscript_codegen::interpreter::InterpretError::Trap {
        kind, pos, message, ..
    } = *source
    else {
        panic!("collection must report a semantic trap");
    };
    assert_eq!(kind, "uncaught-exception");
    // compiler.md §342 rule 15: the detection collection of the outermost
    // exit before the collect call reports at the position of the `throw`.
    assert_eq!((pos.line, pos.col), (11, 55));
    assert_eq!(message, "Error: first");
}

#[test]
fn owning_generic_lambda_fact_key_keeps_function_instances() {
    // Both instances capture the same layout. Only the owner key detects
    // when both creation sites point at the first instance's lambda.
    let sources = [SourceFile::new(
        "instances.ts",
        r#"
function build<T>(value: T): () => i32 {
    const k: i32 = 3;
    return (): i32 => k;
}
export function main(): void {
    const f = build<i32>(1);
    const g = build<string>("x");
    print(`${f()} ${g()}`);
}
"#,
    )];
    let hir = check_program(&sources).expect("generic captures check");
    let mut lir = lower_module(&hir).expect("generic captures lower");
    let mut instance = Vec::new();
    lir_facts::async_environments::compare_with_key(&hir, &lir, &mut instance, true);
    assert!(instance.is_empty(), "clean control: {instance:?}");
    let owned: Vec<_> =
        lir.functions
            .iter()
            .filter(|function| {
                function.kind == lir::FunctionKind::Lambda
                    && function.parameters.first().is_some_and(|parameter| {
                        parameter.kind == lir::ParameterKind::OwnedEnvironment
                    })
            })
            .map(|function| function.id)
            .collect();
    assert_eq!(owned.len(), 2);
    let mut changed = 0;
    for instruction in lir
        .functions
        .iter_mut()
        .flat_map(|function| &mut function.blocks)
        .flat_map(|block| &mut block.instructions)
    {
        if instruction.kind == InstructionKind::MakeClosure(owned[1]) {
            instruction.kind = InstructionKind::MakeClosure(owned[0]);
            changed += 1;
        }
    }
    assert_eq!(changed, 1);
    let mut position_only = Vec::new();
    lir_facts::async_environments::compare_with_key(&hir, &lir, &mut position_only, false);
    assert!(position_only.is_empty(), "{position_only:?}");
    lir_facts::async_environments::compare_with_key(&hir, &lir, &mut instance, true);
    assert!(
        instance.iter().any(|finding| finding
            .contains("an owning lambda drops its capture class layout or environment parameter")),
        "{instance:?}"
    );
}

#[path = "lir/value_box.rs"]
mod value_box;

#[path = "lir/execution_facts.rs"]
mod execution_facts;
#[path = "lir/interpreter_profile.rs"]
mod interpreter_profile;

#[test]
fn undefined_string_assignment_equality_orders() {
    for expr in ["(s = undefined) === t", "t === (s = undefined)"] {
        for present in [false, true] {
            let source = format!("function gs(): string | undefined {{ return \"s\"; }} export function main(): void {{ let s = gs(); const t = {}; print(`${{{expr}}}`); }}", if present { "\"s\"" } else { "gs()" });
            let hir = check_program(&[SourceFile::entry("main.ts", &source)]).unwrap();
            let lir = lower_module(&hir).unwrap();
            verify_module(&lir).unwrap();
        }
    }
}

// §458: one corpus program, interpreter and JIT; 0.252 s measured.
#[test]
fn undefined_nested_corpus_matches_interpreter_and_jit() {
    let accept = corpus::corpus_accept();
    let id = "a646-undefined-below-the-top-level";
    let module = lower_entry(&accept, id);
    let golden = corpus::golden_bytes(&accept, id);
    assert_eq!(
        interpret(&module).expect("undefined nesting interprets"),
        golden
    );
    assert_eq!(
        run_jit(&corpus::entry_sources(&accept, id)).expect("undefined nesting JIT"),
        golden
    );
}

// §458.1 rule 8: top-level descriptor spelling keeps the pin output.
#[test]
fn descriptor_top_level_undefined_interprets() {
    let source = r#"class A { constructor(public n: i32) {} }
function g(n: i32): A | undefined { return n === 0 ? undefined : new A(n); }
@Descriptor class Opt { target!: A | undefined; name?: string = "x"; }
class W { t: A | undefined; constructor(o: Opt) { this.t = o.target; } }
export function main(): void { const w = new W({ target: g(1) }); print(`${w.t === undefined}`); }"#;
    let hir = check_program(&[SourceFile::entry("main.ts", source)]).unwrap();
    let lir = lower_module(&hir).unwrap();
    assert_eq!(interpret(&lir).unwrap(), b"false\n");
}
