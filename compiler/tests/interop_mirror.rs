//! Ingestion of the generated ambient C-header mirror into the checker
//! (compiler.md §12.2): the using program is accepted, and a
//! boundary-rule violation is rejected with its S-code.

#[path = "corpus/interop.rs"]
#[allow(dead_code)]
mod interop;

use std::fs;
use std::path::PathBuf;

use subscript_compiler::{check_program, hir, Diagnostic, Pos, RuleCode, SourceFile, Type};

fn interop_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../corpus/interop")
}

fn mirror() -> SourceFile {
    interop::mirror("interop.generated.d.ts", SourceFile::ambient)
}

fn external_mirror() -> SourceFile {
    interop::mirror("external-device.generated.d.ts", SourceFile::ambient)
}

/// Checks the mirror plus a program snippet.
fn check_with_mirror(program: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    check_program(&[mirror(), SourceFile::new("prog.ts", program)])
}

/// Checks the mirror plus an extra ambient mirror snippet plus a program.
fn check_with_two_mirrors(extra: &str, program: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    check_program(&[
        mirror(),
        SourceFile::ambient("extra.d.ts", extra),
        SourceFile::new("prog.ts", program),
    ])
}

#[test]
fn external_type_resolves_from_the_other_ambient_mirror() {
    check_program(&[
        mirror(),
        external_mirror(),
        SourceFile::new(
            "prog.ts",
            "export function main(): void {\n\
               const device: SubDevice = subDeviceCreate(null);\n\
               const same: SubDevice = subExternalDeviceIdentity(device);\n\
               print(`${subExternalDeviceTag(same, 48)}`);\n\
               subDeviceRelease(same);\n\
             }\n",
        ),
    ])
    .expect("the owner mirror supplies the external type to the whole program");
}

#[test]
fn missing_owner_mirror_reports_the_existing_unknown_type_error() {
    let diagnostics = check_program(&[
        external_mirror(),
        SourceFile::new("prog.ts", "export function main(): void {}\n"),
    ])
    .expect_err("the external mirror alone must not synthesize its missing type");

    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == RuleCode::S016 && diagnostic.message == "unknown type name `SubDevice`"
    }));
}

#[test]
fn missing_cenum_alias_ambient_reports_the_existing_unknown_type_error() {
    let diagnostics = check_program(&[
        SourceFile::ambient(
            "mode.generated.d.ts",
            "// @subscript-c-header include=\"mode.h\"\n\
             // @subscript-c-cenum typedef=\"EngineModeC\" alias=\"EngineMode\"\n\
             declare function engineModeEcho(value: EngineMode): EngineMode;\n",
        ),
        SourceFile::new("prog.ts", "export function main(): void {}\n"),
    ])
    .expect_err("a generated CEnum reference must not synthesize its ambient alias");

    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == RuleCode::S016 && diagnostic.message == "unknown type name `EngineMode`"
    }));
}

#[test]
fn using_program_type_checks_against_the_generated_mirror() {
    let program = fs::read_to_string(interop_dir().join("use-interop.ts")).expect("read use");
    let module = check_program(&[mirror(), SourceFile::new("use-interop.ts", program)])
        .unwrap_or_else(|diags| {
            let rendered: Vec<String> = diags.iter().map(|d| d.to_string()).collect();
            panic!("using-program rejected:\n{}", rendered.join("\n"));
        });

    // Every C function in the header became a foreign symbol with a mapped
    // signature, in declaration order: the chain-payload reader, the six
    // device entries, then the nine typed-slice facades (their `SubSlice*`
    // descriptors absorbed into `T[]`, so each takes a primitive array and
    // returns i32).
    let names: Vec<&str> = module.foreign_fns.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "subChainPayloadValue",
            "subDeviceCreate",
            "subDeviceRetain",
            "subDeviceRelease",
            "subDeviceSubmit",
            "subDeviceSetLogger",
            "subDeviceSetLabel",
            // Q34 deterministic poll primitive.
            "subDevicePoll",
            "subSliceChecksumF32",
            "subSliceChecksumI32",
            "subSliceChecksumF64",
            "subSliceChecksumI64",
            "subSliceChecksumU8",
            "subSliceChecksumI8",
            "subSliceChecksumU16",
            "subSliceChecksumI16",
            "subSliceChecksumF16",
            // §13.2 shapes: flag bit test, embedded-array struct consumer,
            // untyped bulk API + its typed facade.
            "subAccessMatches",
            "subDrawListTotal",
            "subBulkConsume",
            "subBulkConsumeF32",
            // §13.3 async model: deferred-fire register + host pump; plus a
            // production-scale embedded-array consumer.
            "subDeviceOnComplete",
            "subDevicePump",
            "subCommandBufferTotal",
            // §14.1-§14.3 async/Future shapes: chained-flag bit test,
            // by-value struct returns, and an out-field writer.
            "subStageMatches",
            "subFutureMake",
            "subStatsMake",
            "subDeviceQuery",
            // §14.4/§14.5 composed async capstone: kick returns a future by
            // value + two-userdata callback-info; wait takes the out-array of
            // SubWaitEntry.
            "subDeviceKickAsync",
            "subDeviceWait",
            // §27: adjacent count-first scalar parameter pairs.
            "subDeviceSumBytes",
            "subDeviceFillBytes",
            "subDeviceFillShorts",
            // §28: string-view fields in pointer-passed boundary structs.
            "subBoundaryStringCheck",
            "subBoundaryStringFill",
            // §30: nested aggregate + collapsed enum pair scratch.
            "subProbeTextureDescriptorCheck",
            "subProbeTextureDescriptorFill",
            // §31: collapsed opaque-handle pair and nullable handle fields in
            // both aggregate directions.
            "subProbePipelineLayoutCheck",
            "subProbeBindGroupEntryCheck",
            "subProbeBindGroupEntryFill",
            // §32: recursive embedded aggregates and lowered collapsed-pair
            // element arrays.
            "subProbeComputePipelineCheck",
            "subProbeRenderPipelineCheck",
            "subProbeProgrammableStageCheck",
            // §33: nullable struct-pointer members at fragment and blend
            // depth.
            "subProbeFullRenderPipelineCheck",
            // §44: a nullable scalar handle beside two pairs in a
            // scratch-lowered fragment behind a nullable pointer member.
            "subProbeFullRenderPipelineWithHandleCheck",
            // §44.5: nested component aggregates behind a nullable pointer
            // in a target-array element.
            "subProbeFullRenderPipelineWithNestedBlendCheck",
            // §44.6: the same target-array reach-through with a plain,
            // count-less registered struct pointer.
            "subProbeFullRenderPipelineWithUnmarkedBlendCheck",
            // §44.7: two count-less reach-through pointers separated by a
            // by-value aggregate.
            "subProbeBreadthRenderPipelineCheck",
            // §44.8: the downstream-wide descriptor profile.
            "subProbeWideRenderPipelineCheck",
            // §34: registered-handle pair at parameter position.
            "subProbeQueueSubmitCheck",
            // §35: nullable registered handle at parameter position.
            "subProbeSetBindGroupCheck",
            // §47: by-value register-image argument shapes.
            "subByValueI32OneReport",
            "subByValueI32PairReport",
            "subByValueI32TripleReport",
            "subByValueI16I16I32Report",
            "subByValueU8FourReport",
            "subByValueI64PairReport",
            "subByValueF32Hfa2Report",
            "subByValueF32Hfa4Report",
            "subByValueI32F32Report",
            "subByValueI32I64Report",
            "subByValueI64TripleReport",
            // §49: the script-visible borrow-only surface. The create/destroy
            // pair is host-only and absent from the mirror.
            "subHostOwnedStateBorrow",
            "subHostOwnedStateAdvance",
            // §111: the host adapter of a callback registration with an
            // explicit end. The two drivers, the removal request, the
            // pump, the release from inside a callback, the adapter's
            // own observables, and the deliberate rule 14 violation.
            "subRequestStart",
            "subRequestSubscribe",
            "subRequestNotify",
            "subRequestUnsubscribe",
            "subRequestPump",
            "subRequestReleaseActive",
            "subRequestReleaseCount",
            "subRequestMarkLiveBytes",
            "subRequestLiveBytesFellBy",
            "subRequestReleaseAndRefire",
            // §187 rule 5: input structs whose members have no read lowering.
            "subDescReadLayTotal",
            "subDescReadStrTotal",
            "subBorrowArray",
            "subBorrowString",
            "subBorrowMember",
            "subBorrowPointer",
            "subBorrowMemberPointer",
            "subBorrowMemberString",
            "subBorrowScratchArray",
            "subFixedInts",
            "subFixedReadInts",
            "subFixedBytes",
            "subFixedLays",
            "subFixedHandles",
            "subFixedStrings",
            "subFixedSum",
            "subFixedReadLays",
            "subFixedTwoLays",
            "subFixedLayPointer",
            "sub325Replace",
            "sub325First",
            "sub325Indirect",
            "sub325Texts",
            "sub325Write",
            "sub325Empty",
            "sub325Null",
            "sub325Pointer",
            "sub325Bytes",
            "sub325Userdata",
            "sub325Callback",
            "sub325BadPair",
            "sub325Received",
            "sub325ReceivedNull",
            "sub325Read",
            "sub325Unchanged",
            "sub325Descriptor",
            "sub325ReceivedScratch",
            "sub325ReceivedScratchNull",
            "sub325Embedded",
            "sub325Graph",
            "sub325Nested",
            "sub325NestedReceive",
            "sub325WatchEight",
            "sub325Recursive",
            "sub325WatchNested",
            "sub325Shrink",
            "sub325ShrinkMutable",
            "sub325ShrinkScratch",
            "sub325ShrinkCallbacks",
            "sub325ShrinkGroups",
            "sub325ShrinkReentrant",
            "sub325ShrinkIndirect",
            "sub325ShrinkReentrantGroups",
            "sub326Pairs",
            "sub326Read",
            "sub326Strings",
            "sub326Bytes",
            "sub326Nested",
            "sub326Links",
            "sub326ByteCompare",
            "sub327Fill",
            "sub327Callback",
            "sub327Registration",
            "sub327Receive",
            "sub327Keep",
            "sub328SameCallbacks",
        ]
    );

    // The typed-slice facades map their `{const T*; size_t}` descriptor to
    // `T[]` for each primitive element type, and return i32.
    let f32_slice = module
        .foreign_fns
        .iter()
        .find(|f| f.name == "subSliceChecksumF32")
        .unwrap();
    assert_eq!(f32_slice.params[0].ty, Type::Array(Box::new(Type::F32)));
    assert_eq!(f32_slice.ret, Type::I32);
    let i64_slice = module
        .foreign_fns
        .iter()
        .find(|f| f.name == "subSliceChecksumI64")
        .unwrap();
    assert_eq!(i64_slice.params[0].ty, Type::Array(Box::new(Type::I64)));
    let f16_slice = module
        .foreign_fns
        .iter()
        .find(|f| f.name == "subSliceChecksumF16")
        .unwrap();
    assert_eq!(f16_slice.params[0].ty, Type::Array(Box::new(Type::F16)));
    let packet = module
        .classes
        .iter()
        .find(|c| c.name == "SubNarrowPacket")
        .expect("production-shaped narrow packet");
    assert_eq!(
        packet
            .fields
            .iter()
            .map(|f| f.ty.clone())
            .collect::<Vec<_>>(),
        vec![
            Type::U8,
            Type::I16,
            Type::F16,
            Type::U64,
            Type::I8,
            Type::U16,
            Type::F32,
        ]
    );

    // subDeviceCreate returns the branded handle (a nominal class type),
    // and its chain parameter is the `Struct | null` boundary form.
    let create = module
        .foreign_fns
        .iter()
        .find(|f| f.name == "subDeviceCreate")
        .expect("subDeviceCreate foreign declaration");
    assert!(matches!(create.ret, Type::Class(_)), "handle return type");
    assert!(
        matches!(create.params[0].ty, Type::Nullable(_, _)),
        "chain param is `SubChainHeader | null`"
    );

    let borrow_host_state = module
        .foreign_fns
        .iter()
        .find(|function| function.name == "subHostOwnedStateBorrow")
        .expect("R21 borrow-only host-state accessor");
    assert!(matches!(borrow_host_state.ret, Type::Class(_)));
    assert!(borrow_host_state.params.is_empty());
    let advance_host_state = module
        .foreign_fns
        .iter()
        .find(|function| function.name == "subHostOwnedStateAdvance")
        .expect("R21 borrowed host-state counter access");
    assert!(matches!(advance_host_state.params[0].ty, Type::Class(_)));
    assert_eq!(advance_host_state.ret, Type::I32);

    // subDeviceSetLabel takes a mapped `string` (string-view boundary
    // form), and subDeviceSubmit a mapped `u32[]` (array-pair descriptor).
    let set_label = module
        .foreign_fns
        .iter()
        .find(|f| f.name == "subDeviceSetLabel")
        .unwrap();
    assert_eq!(set_label.params[1].ty, Type::Str);
    let submit = module
        .foreign_fns
        .iter()
        .find(|f| f.name == "subDeviceSubmit")
        .unwrap();
    assert_eq!(submit.params[1].ty, Type::Array(Box::new(Type::U32)));

    let set_bind_group = module
        .foreign_fns
        .iter()
        .find(|f| f.name == "subProbeSetBindGroupCheck")
        .expect("nullable handle parameter");
    assert!(matches!(set_bind_group.params[0].ty, Type::Class(_)));
    assert!(matches!(set_bind_group.params[1].ty, Type::Nullable(_, _)));

    let sum_bytes = module
        .foreign_fns
        .iter()
        .find(|f| f.name == "subDeviceSumBytes")
        .expect("const scalar parameter pair");
    assert_eq!(sum_bytes.params.len(), 1);
    assert_eq!(sum_bytes.params[0].ty, Type::Array(Box::new(Type::U8)));
    assert_eq!(
        sum_bytes.params[0].foreign_provenance,
        Some(hir::ForeignTypeProvenance::ScalarPair {
            element: "uint8_t".to_string(),
            element_const: true,
        })
    );

    let string_record = module
        .classes
        .iter()
        .find(|class| class.name == "SubBoundaryStringRecord")
        .expect("string-field boundary struct");
    assert_eq!(string_record.fields[0].ty, Type::Str);

    let texture_descriptor = module
        .classes
        .iter()
        .find(|class| class.name == "SGPUProbeTextureDescriptor")
        .expect("R7 texture descriptor");
    assert_eq!(texture_descriptor.fields.len(), 8);
    assert_eq!(texture_descriptor.fields[0].ty, Type::Str);
    assert!(matches!(texture_descriptor.fields[1].ty, Type::Class(_)));
    assert!(matches!(
        texture_descriptor.fields[2].ty,
        Type::Array(ref element) if matches!(**element, Type::Enum(_))
    ));
    assert!(
        texture_descriptor
            .fields
            .iter()
            .all(|field| field.name != "viewFormatsCount"),
        "collapsed pair count must not enter HIR"
    );

    // The using program's foreign calls became `Callee::Foreign` calls.
    let main = module.functions.iter().find(|f| f.name == "main").unwrap();
    let mut foreign_calls = 0;
    for stmt in &main.body {
        if let hir::Stmt::Let { init, .. } = stmt {
            if let hir::ExprKind::Call {
                callee: hir::Callee::Foreign(_),
                ..
            } = &init.kind
            {
                foreign_calls += 1;
            }
        } else if let hir::Stmt::Expr(e) = stmt {
            if let hir::ExprKind::Call {
                callee: hir::Callee::Foreign(_),
                ..
            } = &e.kind
            {
                foreign_calls += 1;
            }
        }
    }
    assert!(
        foreign_calls >= 4,
        "expected several foreign calls, got {foreign_calls}"
    );
}

fn first_code(program: &str) -> RuleCode {
    let diags = check_with_mirror(program).expect_err("expected rejection");
    diags[0].code
}

#[test]
fn nullable_handle_used_without_narrowing_is_rejected() {
    // A `SubDevice | null` passed where a bare `SubDevice` is expected:
    // the nullable handle must be narrowed first.
    let code = first_code(
        "export function main(): void {\n  let d: SubDevice | null = null;\n  subDeviceRetain(d);\n}\n",
    );
    assert_eq!(code, RuleCode::S005);
}

#[test]
fn cross_assigning_two_handle_types_is_rejected() {
    // Two distinct opaque handles are nominal and non-interchangeable.
    let extra = "// @subscript-c-header include=\"handles.h\"\n\
                 interface HandleA { readonly __sub_handle_HandleA: never; }\n\
                 interface HandleB { readonly __sub_handle_HandleB: never; }\n\
                 declare function getA(): HandleA;\n\
                 declare function takeB(b: HandleB): void;\n";
    let diags = check_with_two_mirrors(
        extra,
        "export function main(): void {\n  takeB(getA());\n}\n",
    )
    .expect_err("cross-assignment must be rejected");
    assert_eq!(diags[0].code, RuleCode::S005);
}

#[test]
fn general_union_in_program_is_still_s011() {
    let code = first_code("let x: i32 | string = 1;\n");
    assert_eq!(code, RuleCode::S011);
}

#[test]
fn boundary_value_class_with_null_is_accepted_in_ordinary_code() {
    // §33.5 makes the nullable boundary form a managed handle in members,
    // elements, and locals outside the mirror as well.
    check_with_mirror(
        "export function main(): void {\n  let c: SubChainHeader | null = null;\n  print(`${c === null}`);\n}\n",
    )
    .expect("ordinary nullable boundary declaration checks");
}

#[test]
fn embedded_header_value_reads_are_rejected_at_each_context() {
    let programs = [
        (
            "binding",
            "export function main(): void {\n\
               const extension: SubChainExtA = new SubChainExtA(\n\
                 new SubChainHeader(SubChainKind.SUB_CHAIN_KIND_EXT_A, null), 1, 2);\n\
               const header: SubChainHeader = extension.header;\n\
               print(`${header.sType}`);\n\
             }\n",
        ),
        (
            "argument",
            "function takeHeader(header: SubChainHeader): void { print(`${header.sType}`); }\n\
             export function main(): void {\n\
               const extension: SubChainExtA = new SubChainExtA(\n\
                 new SubChainHeader(SubChainKind.SUB_CHAIN_KIND_EXT_A, null), 1, 2);\n\
               takeHeader(extension.header);\n\
             }\n",
        ),
        (
            "return",
            "function copyHeader(extension: SubChainExtA): SubChainHeader {\n\
               return extension.header;\n\
             }\n\
             export function main(): void {}\n",
        ),
        (
            "boundary field",
            "export function main(): void {\n\
               const extension: SubChainExtA = new SubChainExtA(\n\
                 new SubChainHeader(SubChainKind.SUB_CHAIN_KIND_EXT_A, null), 1, 2);\n\
               const copy: SubChainExtA = new SubChainExtA(extension.header, 3, 4);\n\
               print(`${copy.header.sType}`);\n\
             }\n",
        ),
    ];

    for (context, program) in programs {
        let diagnostics =
            check_with_mirror(program).expect_err("embedded header copy must fail with S100");
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.code == RuleCode::S100
                    && diagnostic
                        .message
                        .contains("embedded header `SubChainExtA.header` cannot be copied")
            }),
            "embedded header {context} diagnostics: {diagnostics:?}"
        );
    }
}

#[test]
fn constructing_an_opaque_handle_is_rejected() {
    let code =
        first_code("export function main(): void {\n  const d: SubDevice = new SubDevice();\n}\n");
    assert_eq!(code, RuleCode::S100);
}

#[test]
fn flag_set_alias_and_ambient_const_ingest() {
    // The flag-set Q13 rule through an inline mirror: a flag typedef
    // becomes a `u64` alias, and each member is the accepted mirror
    // constant form `declare const X: T & V;` (compiler.md §364 rule 1),
    // usable in `u64` bitwise ops.
    let extra = "type SubFlags = u64;\n\
                 declare const SUB_FLAG_A: SubFlags & 1;\n\
                 declare const SUB_FLAG_B: SubFlags & 2;\n";
    check_with_two_mirrors(
        extra,
        "export function main(): void {\n  const f: u64 = SUB_FLAG_A | SUB_FLAG_B;\n  print(`${f}`);\n}\n",
    )
    .expect("flag-set alias and ambient constants type-check");
}

#[test]
fn foreign_function_used_as_a_value_is_rejected() {
    let code = first_code(
        "export function main(): void {\n  const f: (chain: SubChainHeader | null) => SubDevice = subDeviceCreate;\n}\n",
    );
    // The annotation itself uses the boundary `Struct | null` form in
    // ordinary code, which is rejected first (S011); either way the
    // program is rejected. Assert on the simpler form below instead.
    let _ = code;
    let code2 = first_code("export function main(): void {\n  subDeviceRelease;\n}\n");
    assert_eq!(code2, RuleCode::S100);
}

/// The one diagnostic for a mirror variable declaration outside the
/// accepted form (compiler.md §136.1 rule 2, §364 rule 8).
fn mirror_variable_diagnostic(name: &str, line: u32, col: u32) -> (RuleCode, String, Pos) {
    (
        RuleCode::S100,
        format!(
            "mirror variable `{name}` is outside the decided surface; the one accepted \
             form is `declare const X: T & V;`"
        ),
        Pos::new("mirror.d.ts", line, col),
    )
}

fn diagnostic_triples(errors: &[Diagnostic]) -> Vec<(RuleCode, String, Pos)> {
    errors
        .iter()
        .map(|error| (error.code, error.message.clone(), error.pos.clone()))
        .collect()
}

#[test]
fn typed_mirror_constant_is_rejected_at_its_name() {
    let errors = check_program(&[
        SourceFile::ambient("mirror.d.ts", "declare const K: i32;"),
        SourceFile::entry("main.ts", "export function main(): void { print(`${K}`); }"),
    ])
    .expect_err("a typed mirror constant carries no value");
    assert_eq!(
        diagnostic_triples(&errors),
        vec![mirror_variable_diagnostic("K", 1, 15)]
    );
}

#[test]
fn every_other_mirror_variable_form_reports_once_at_its_name() {
    let start = std::time::Instant::now();
    // (declaration, column of the declared name, statements that use it)
    for (form, col, uses) in [
        ("declare const N: i32;", 15, "print(`${N}`);"),
        ("declare let N: i32;", 13, "print(`${N}`); N = 3;"),
        ("declare var N: i32;", 13, "print(`${N}`); N = 3;"),
        (
            "declare const N: u64;",
            15,
            "const n: u64 = N | X; print(`${n}`);",
        ),
        ("declare const N;", 15, "print(`${N}`);"),
        (
            "declare const N = 1;",
            15,
            "print(`${N}`); const m: u64 = N;",
        ),
        ("declare const N = 1.5;", 15, "print(`${N}`);"),
        ("declare const N = -1;", 15, "print(`${N}`);"),
        (
            "declare const N = 18446744073709551616;",
            15,
            "print(`${N}`);",
        ),
    ] {
        let mirror = format!("declare const X: u64 & 1;\n{form}\n");
        let errors = check_program(&[
            SourceFile::ambient("mirror.d.ts", mirror.as_str()),
            SourceFile::entry(
                "main.ts",
                format!("export function main(): void {{ print(`${{X}}`); {uses} }}"),
            ),
        ])
        .expect_err(form);
        assert_eq!(
            diagnostic_triples(&errors),
            vec![mirror_variable_diagnostic("N", 2, col)],
            "{form}"
        );
    }
    // compiler.md §341 rule 6a: an ambient mutable initializer is a parse error.
    let errors = check_program(&[
        SourceFile::ambient(
            "mirror.d.ts",
            "declare const X: u64 & 1;\ndeclare let N = 1;\n",
        ),
        SourceFile::entry(
            "main.ts",
            "export function main(): void { print(`${X}`); print(`${N}`); N = 3; }",
        ),
    ])
    .expect_err("an ambient mutable initializer is invalid TypeScript");
    assert_eq!(
        diagnostic_triples(&errors),
        vec![(
            RuleCode::S100,
            "parse error: Initializers are not allowed in ambient contexts.".into(),
            Pos::new("mirror.d.ts", 2, 17)
        )],
    );
    // Control: the accepted form in the same mirror checks clean and folds.
    let module = check_program(&[
        SourceFile::ambient("mirror.d.ts", "declare const X: u64 & 1;\n"),
        SourceFile::entry("main.ts", "export function main(): void { print(`${X}`); }"),
    ])
    .expect("the accepted mirror constant form");
    assert!(module.globals.is_empty(), "{:?}", module.globals);
    eprintln!("mirror variable forms: {:?}", start.elapsed());
}

// compiler.md §324 acceptance 4: const reaches HIR for scalar and struct arrays.
#[test]
fn fixed_array_parameter_const_provenance_reaches_the_checker() {
    let module =
        check_with_mirror("export function main(): void {} ").expect("generated mirror checks");
    for (name, constant) in [
        ("subFixedReadInts", true),
        ("subFixedInts", false),
        ("subFixedStrings", false),
    ] {
        let function = module
            .foreign_fns
            .iter()
            .find(|f| f.name == name)
            .expect("array fixture");
        assert!(matches!(function.params[0].ty, Type::FixedArray(..)));
        assert_eq!(
            function.params[0].foreign_provenance == Some(hir::ForeignTypeProvenance::ConstPointer),
            constant,
            "{name}"
        );
    }
}

// A missing record is a mutable read root, derived from the mirror declaration.
#[test]
fn handwritten_fixed_array_without_const_record_is_a_read_position() {
    let declaration = "// @subscript-c-header include=\"array.h\"\ndeclare class ArraySlot { userdata: object | null; constructor(userdata: object | null); }\ndeclare function arrayRead(values: FixedArray<ArraySlot, 2>): void;\n";
    let program = SourceFile::new("main.ts", "export function main(): void {}");
    let mutable = check_program(&[
        SourceFile::ambient("array.d.ts", declaration),
        program.clone(),
    ])
    .expect("compiler.md §325 compares changed userdata slots");
    assert_eq!(mutable.foreign_fns[0].params[0].foreign_provenance, None);
    let constant = format!("// @subscript-c-parameter function=\"arrayRead\" parameter=\"values\" const=true\n{declaration}");
    let module = check_program(&[SourceFile::ambient("array.d.ts", constant), program])
        .expect("const input does not read C writes");
    assert_eq!(
        module.foreign_fns[0].params[0].foreign_provenance,
        Some(hir::ForeignTypeProvenance::ConstPointer)
    );
}

#[test]
fn mirror_field_needs_an_annotation() {
    let errors = check_program(&[
        SourceFile::ambient("mirror.d.ts", "class C { v = 3; }"),
        SourceFile::entry("main.ts", "export function main(): void {}"),
    ])
    .unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, RuleCode::S100);
    assert_eq!(
        errors[0].message,
        "field `v` of a mirror class needs a type annotation"
    );
    assert_eq!(errors[0].pos, Pos::new("mirror.d.ts", 1, 11));
    check_program(&[
        SourceFile::ambient("mirror.d.ts", "declare class C { v: i32; }"),
        SourceFile::entry("main.ts", "export function main(): void {}"),
    ])
    .unwrap();
}
