//! Test module cost (debug): 219 checker calls, measured 0.04 s.
use super::*;

#[test]
fn map_set_key_whitelist_rejections_name_q24() {
    for key in [
        "f16",
        "i32[]",
        "FixedArray<i32, 2>",
        "object",
        "(x: i32) => i32",
        "C | null",
        "void",
        "Map<i32, i32>",
        "Set<i32>",
    ] {
        let src = format!(
            "class C {{ x: i32; constructor() {{ this.x = 1; }} }}\n\
             export function main(): void {{\n\
               const map: Map<{key}, i32> = new Map<{key}, i32>();\n\
               print(`${{map.size}}`);\n\
             }}\n"
        );
        let err = check_one(&src).unwrap_err();
        if key == "void" {
            assert_eq!(err[0].code, RuleCode::S100, "{err:?}");
            assert_eq!(
                err[0].divergence,
                Some(crate::divergence::Divergence::VoidValue)
            );
        } else {
            assert_eq!(err[0].code, RuleCode::S014, "{key}: {err:?}");
            assert!(err[0].message.contains("Q24"), "{key}: {}", err[0].message);
        }
    }
    let err = check_one(
        "@ValueType\nclass V { x: i32; constructor() { this.x = 1; } }\n\
         export function main(): void {\n\
           const set: Set<V> = new Set<V>();\n\
           print(`${set.size}`);\n\
         }\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(err[0].message.contains("Q24"));
}

#[test]
fn nested_container_value_does_not_inherit_key_resolution_context() {
    let err = check_one(
        "export function main(): void {\n\
           const map: Map<Map<i32, object>, i32> = \
             new Map<Map<i32, object>, i32>();\n\
           print(`${map.size}`);\n\
         }\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S011);
    assert!(err[0].message.contains("boundary-only"));
}

#[test]
fn literal_and_computed_nan_keys_are_accepted() {
    check_one(
        "export function main(): void {\n\
           const map: Map<f64, i32> = new Map<f64, i32>();\n\
           map.set(NaN, 1);\n\
           const set: Set<f64> = new Set<f64>();\n\
           set.add(Number.NaN);\n\
           print(`${map.has(NaN)} ${set.has(NaN)}`);\n\
         }\n",
    )
    .expect("literal NaN keys are accepted");
    check_one(
        "export function main(): void {\n\
           const map: Map<f64, i32> = new Map<f64, i32>();\n\
           const zero: f64 = 0.0;\n\
           const nan: f64 = zero / zero;\n\
           map.set(nan, 1);\n\
           print(`${map.has(nan)} ${map.size}`);\n\
         }\n",
    )
    .expect("computed NaN key is accepted");
}

#[test]
fn number_q25_q26_surface_types_and_rejections() {
    check_one(
        "export function main(): void {\n\
           const parsed: f64 = parseInt(\"ff\", 16);\n\
           const decimal: f64 = parseFloat(\"1.5tail\");\n\
           const parsedStatic: f64 = Number.parseInt(\"ff\", 16);\n\
           const decimalStatic: f64 = Number.parseFloat(\"1.5tail\");\n\
           const f: f32 = 1.25;\n\
           print(`${Number.MAX_SAFE_INTEGER} ${Number.isNaN(Number.NaN)} \
                    ${Number.isFinite(parsed)} ${Number.isInteger(decimal)} \
                    ${Number.isSafeInteger(parsed)}`);\n\
           print(f.toFixed(1));\n\
           print(f.toString(16));\n\
           print(parsed.toExponential());\n\
           print(decimal.toPrecision(2));\n\
           const leading: i32 = Math.clz32(0 as u32);\n\
           const wrapped: i32 = Math.imul(2147483647, 2);\n\
           const rounded: f64 = Math.fround(1.1);\n\
           print(`${leading} ${wrapped} ${rounded} ${parsedStatic} ${decimalStatic}`);\n\
         }\n",
    )
    .expect("accepted Q25/Q26 surface");

    for body in [
        "Number(1.0);",
        "parseInt(\"1\");",
        "Number.parseInt(\"1\");",
    ] {
        let err =
            check_one(&format!("export function main(): void {{\n  {body}\n}}\n")).unwrap_err();
        assert_eq!(err[0].code, RuleCode::S014, "{body}: {err:?}");
        assert!(err[0].message.contains("Q25"), "{body}: {}", err[0].message);
    }

    for body in ["(1.0 as f64).toPrecision();", "(1.0 as f64).toString();"] {
        let err =
            check_one(&format!("export function main(): void {{\n  {body}\n}}\n")).unwrap_err();
        assert_eq!(err[0].code, RuleCode::S014, "{body}: {err:?}");
        assert!(err[0].message.contains("Q26"), "{body}: {}", err[0].message);
    }
}

#[test]
fn map_get_is_nullable_only_for_reference_values() {
    let module = check_one(
        "class C { x: i32; constructor() { this.x = 1; } }\n\
         export function main(): void {\n\
           const map: Map<string, C> = new Map<string, C>();\n\
           const value = map.get(\"x\");\n\
           print(`${value === undefined}`);\n\
         }\n",
    )
    .expect("reference-valued get checks");
    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("main");
    let hir::Stmt::Let { ty, .. } = &main.body[1] else {
        panic!("expected get binding");
    };
    // §195.7 rule 2: HIR carries the `null` spelling of the `undefined` result.
    assert!(
        matches!(ty, Type::Nullable(inner, crate::types::Absence::Null) if matches!(**inner, Type::Class(_)))
    );

    let err = check_one(
        "export function main(): void {\n\
           const map: Map<i32, i32> = new Map<i32, i32>();\n\
           print(`${map.get(1)}`);\n\
         }\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(err[0].message.contains("getOr"));
}

#[test]
fn q30_accepts_fused_container_iteration_and_array_literal_spread() {
    check_one(
        "export function main(): void {\n\
           const map: Map<i32, i32> = new Map<i32, i32>();\n\
           const set: Set<i32> = new Set<i32>();\n\
           for (const key of map.keys()) { print(`${key}`); }\n\
           for (const value of map.values()) { print(`${value}`); }\n\
           const values: i32[] = [...set];\n\
           print(`${values.length}`);\n\
         }\n",
    )
    .expect("Q30 container traversal and literal spread");

    let err = check_one(
        "export function main(): void {\n\
           const map: Map<i32, i32> = new Map<i32, i32>();\n\
           const keys = map.keys();\n\
         }\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(err[0].message.contains("direct subject"));
}

/// compiler.md §104.1 rules 1 and 2: both positions reject a bare
/// `Map`, and neither reads how the bound value is used.
#[test]
fn a_bare_map_is_rejected_in_both_iteration_positions() {
    let forms = [
        "for (const key of map) { print(`${key}`); }",
        "for (const key of map) { const value: i32 = key; print(`${value}`); }",
        "const keys = [...map]; print(`${keys.length}`);",
        "const keys: i32[] = [...map]; print(`${keys.length}`);",
    ];
    for form in forms {
        let source = format!(
            "export function main(): void {{\n\
               const map: Map<i32, i32> = new Map<i32, i32>();\n\
               {form}\n\
             }}\n"
        );
        let Err(err) = check_one(&source) else {
            panic!("a bare Map must be rejected in `{form}`");
        };
        assert_eq!(err[0].code, RuleCode::S014, "{form}");
        assert!(
            err[0].message.contains("bare `Map`")
                && err[0].message.contains("`[K, V]` pair")
                && err[0].message.contains("no tuple representation"),
            "{form}: {}",
            err[0].message
        );
    }
}

/// compiler.md §105.1 rule 1: `Array` resolves through ordinary name
/// resolution, so an ordinary declaration shadows it.
#[test]
fn a_user_declaration_shadows_the_array_namespace() {
    check_one(
        "export function main(): void {\n\
           const Array: i32 = 3;\n\
           print(`${Array}`);\n\
         }\n",
    )
    .expect("a local binding named Array shadows the builtin namespace");

    // The shadow owns the member path too: `from` here is the
    // user's method, not §105.2's builtin.
    check_one(
        "class Source {\n\
           from(value: i32): i32 { return value; }\n\
         }\n\
         export function main(): void {\n\
           const Array: Source = new Source();\n\
           print(`${Array.from(3)}`);\n\
         }\n",
    )
    .expect("a local binding named Array owns `Array.from`");
}

/// compiler.md §105.1 rule 2: the general unknown-name diagnostic
/// keeps its meaning, and no `Array` divergence attaches to it.
#[test]
fn the_array_namespace_leaves_the_unknown_name_diagnostic_alone() {
    let err = check_one("const n: i32 = zz;\n").expect_err("an unknown name is rejected");
    assert_eq!(err[0].code, RuleCode::S016);
    assert!(err[0].message.contains("unknown name `zz`"), "{err:#?}");
    assert!(err[0].divergence.is_none(), "{err:#?}");
}

/// compiler.md §105.2 rule 1: the four accepted sources, and rule 5's
/// explicit type argument.
#[test]
fn array_from_accepts_every_recorded_source() {
    check_one(
        "export function main(): void {\n\
           const xs: i32[] = [1, 2];\n\
           const fixed: FixedArray<i32, 2> = [3, 4];\n\
           const set: Set<i32> = new Set<i32>();\n\
           const a: i32[] = Array.from(xs);\n\
           const b: i32[] = Array.from(fixed);\n\
           const c: i32[] = Array.from(set);\n\
           const d: string[] = Array.from(\"ab\");\n\
           const e: i32[] = Array.from<i32>([]);\n\
           print(`${a.length}${b.length}${c.length}${d.length}${e.length}`);\n\
         }\n",
    )
    .expect("§105.2 rule 1 accepts every source");

    // Rule 5's other half: with no type argument the empty literal
    // is checked with no contextual type.
    let err = check_one(
        "export function main(): void {\n\
           const xs: i32[] = Array.from([]);\n\
           print(`${xs.length}`);\n\
         }\n",
    )
    .expect_err("an untyped empty source keeps the empty-literal rejection");
    assert_eq!(err[0].code, RuleCode::S100);
    assert!(err[0].message.contains("empty array literal"), "{err:#?}");
}

/// compiler.md §105.5: `Array.from(map)` serves both `tsc` classes.
/// §79 rule 6 puts the unannotated form in the corpus, and this
/// test pins the annotated one.
///
/// This half is the rejection here. `compiler/tests/tsc_corpus.rs`
/// is the `tsc` half. It runs the pinned TypeScript compiler on the
/// same form and compares the code it measures.
#[test]
fn the_annotated_array_from_map_is_rejected_here() {
    let err = check_one(
        "export function main(): void {\n\
           const map: Map<i32, string> = new Map<i32, string>();\n\
           map.set(1, \"one\");\n\
           const keys: i32[] = Array.from(map);\n\
           print(`${keys.length}`);\n\
         }\n",
    )
    .expect_err("the annotated form is rejected here too");
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(err[0].message.contains("`[K, V]` pair"), "{err:#?}");
}

/// compiler.md §105.2 rule 6: three rejected sources, three reasons.
/// One shared message names a prerequisite that two of them do not
/// have.
#[test]
fn each_rejected_array_from_source_states_its_own_reason() {
    let cases = [
        (
            "const map: Map<i32, i32> = new Map<i32, i32>();\n                   const out = Array.from(map);",
            "`[K, V]` pair",
        ),
        (
            "const out = Array.from(gen());",
            "single-use",
        ),
        (
            "const map: Map<i32, i32> = new Map<i32, i32>();\n                   const out = Array.from(map.keys());",
            "direct subject",
        ),
    ];
    for (body, needle) in cases {
        let source = format!(
            "function* gen(): Generator<i32> {{ yield 1; }}\n\
             export function main(): void {{\n                   {body}\n                   print(`${{out.length}}`);\n\
             }}\n"
        );
        let err = check_one(&source).unwrap_err();
        assert_eq!(err[0].code, RuleCode::S014, "{body}");
        assert!(
            err[0].message.contains(needle),
            "{body}: {}",
            err[0].message
        );
    }
}

/// compiler.md §105.3: the other three members are rejected, each
/// with its own record, and none of them is a candidate refusal.
#[test]
fn the_other_array_members_carry_their_own_rejection() {
    let cases = [
        ("const flag: boolean = Array.isArray(xs);", "statically"),
        (
            "const made: i32[] = Array.of<i32>(...[1, 2]);",
            "variadic-parameter prerequisite",
        ),
        ("const sized: i32[] = new Array<i32>(3);", "array hole"),
    ];
    for (body, needle) in cases {
        let source = format!(
            "export function main(): void {{\n\
             \x20 const xs: i32[] = [1, 2];\n\
             \x20 {body}\n\
             \x20 print(`${{xs.length}}`);\n\
             }}\n"
        );
        let err = check_one(&source).unwrap_err();
        assert_eq!(err[0].code, RuleCode::S014, "{body}");
        assert!(
            err[0].message.contains(needle),
            "{body}: {}",
            err[0].message
        );
        assert!(
            err[0].divergence.is_some(),
            "{body}: a tsc-accepted form must carry a §79 variant"
        );
    }
}

/// compiler.md §103.8 rule 1: a rejected call still walks its
/// arguments, so an unknown name inside one reaches the user beside
/// the rejection. Every early return of the `Array.from` check
/// walks the argument list.
#[test]
fn a_rejected_array_call_still_reports_an_unknown_argument_name() {
    for body in [
        "const xs: i32[] = Array.from(...nope);",
        "const xs: i32[] = Array.from(nope, nope);",
        "const xs: i32[] = Array.from(nope, nope, nope, nope);",
        "const flag: boolean = Array.isArray(nope);",
    ] {
        let source =
            format!("export function main(): void {{\n\x20 {body}\n\x20 print(`x`);\n}}\n");
        let err = check_one(&source).unwrap_err();
        assert!(
            err.iter()
                .any(|diagnostic| diagnostic.code == RuleCode::S016
                    && diagnostic.message.contains("unknown name `nope`")),
            "{body}: {err:#?}"
        );
    }
}

/// compiler.md §105.4: `Array` is a namespace, so it is not a value
/// and a member read is not a value.
#[test]
fn the_array_namespace_is_not_a_value() {
    for body in [
        "const held = Array;",
        "const held = Array.from;",
        "const held = Array.isArray;",
    ] {
        let source =
            format!("export function main(): void {{\n\x20 {body}\n\x20 print(`x`);\n}}\n");
        let err = check_one(&source).unwrap_err();
        assert_eq!(err[0].code, RuleCode::S014, "{body}");
    }
}

/// compiler.md §104.4: one rejection states one reason. A spread
/// literal whose only operand is rejected carries that diagnostic
/// alone. The empty-literal reason names a shape this literal does
/// not have, so this literal does not carry it.
#[test]
fn a_rejected_spread_operand_reports_one_reason() {
    let err = check_one(
        "export function main(): void {\n\
           const map: Map<i32, i32> = new Map<i32, i32>();\n\
           const keys = [...map];\n\
           print(`${keys.length}`);\n\
         }\n",
    )
    .expect_err("a bare Map operand is rejected");
    assert_eq!(err.len(), 1, "{err:#?}");
    assert_eq!(err[0].code, RuleCode::S014);

    // The control: the empty-literal reason still fires where the
    // literal really is empty.
    let empty = check_one(
        "export function main(): void {\n\
           const values = [];\n\
           print(`${values.length}`);\n\
         }\n",
    )
    .expect_err("an empty array literal with no context is rejected");
    assert_eq!(empty[0].code, RuleCode::S100);
    assert!(
        empty[0].message.contains("empty array literal"),
        "{}",
        empty[0].message
    );
}

/// compiler.md §104.6: the typed forms cannot become reject corpus
/// entries, because §79 rule 6 fixes each site's variant and §79
/// rule 4 then forbids a `tsc: rejects` entry there. This test is
/// the pin instead.
///
/// This half is the rejection here. `compiler/tests/tsc_corpus.rs`
/// is the `tsc` half. It runs the pinned TypeScript compiler on the
/// same forms and compares the codes it measures.
#[test]
fn the_typed_bare_map_forms_are_rejected_here() {
    let forms = [
        "  const keys: i32[] = [...map];\n  print(`${keys.length}`);",
        "  for (const key of map) {\n    const n: i32 = key;\n    print(`${n}`);\n  }",
    ];
    for form in forms {
        let source = format!(
            "export function main(): void {{\n\
             \x20 const map: Map<i32, string> = new Map<i32, string>();\n\
             \x20 map.set(1, \"one\");\n\
             {form}\n\
             }}\n"
        );
        let Err(err) = check_one(&source) else {
            panic!("the typed form must be rejected here: {form}");
        };
        assert_eq!(err[0].code, RuleCode::S014, "{form}");
        assert!(
            err[0].message.contains("bare `Map`"),
            "{form}: {}",
            err[0].message
        );
    }
}

/// The narrowing of §104.1 rule 3 reaches no other subject or
/// operand type.
#[test]
fn the_bare_map_rejection_leaves_every_other_container_accepted() {
    check_one(
        "function* one(): Generator<i32> { yield 1; }\n\
         export function main(): void {\n\
           const map: Map<i32, i32> = new Map<i32, i32>();\n\
           const set: Set<i32> = new Set<i32>();\n\
           const fixed: FixedArray<i32, 2> = [1, 2];\n\
           for (const key of map.keys()) { print(`${key}`); }\n\
           for (const value of map.values()) { print(`${value}`); }\n\
           for (const value of set) { print(`${value}`); }\n\
           for (const value of fixed) { print(`${value}`); }\n\
           for (const point of \"ab\") { print(point); }\n\
           for (const value of one()) { print(`${value}`); }\n\
           const values: i32[] = [...set, ...fixed];\n\
           print(`${values.length}`);\n\
         }\n",
    )
    .expect("§104.1 rule 3 leaves the other containers accepted");
}

#[test]
fn map_group_by_and_set_algebra_are_accepted_by_q27() {
    check_one(
        "export function main(): void {\n\
           const set: Set<i32> = new Set<i32>();\n\
           const grouped: Map<i32, i32[]> = Map.groupBy(\n\
             [1],\n\
             (value: i32): i32 => value,\n\
           );\n\
           set.union(set);\n\
           set.intersection(set);\n\
           set.difference(set);\n\
           set.symmetricDifference(set);\n\
           print(`${grouped.size} ${set.isSubsetOf(set)} ${set.isSupersetOf(set)} ${set.isDisjointFrom(set)}`);\n\
         }\n",
    )
    .expect("Q27 stage 4 Map/Set surface checks");
}

#[test]
fn q27_array_index_arity_does_not_reach_map_or_set_callbacks() {
    for (surface, expected_text, source) in [
        (
            "Map.forEach",
            "Q24",
            "export function main(): void {\n\
               const map: Map<i32, i32> = new Map<i32, i32>();\n\
               map.forEach((value: i32, key: i32, index: i32): void => {});\n\
             }\n",
        ),
        (
            "Set.forEach",
            "Q24",
            "export function main(): void {\n\
               const set: Set<i32> = new Set<i32>();\n\
               set.forEach((value: i32, index: i32): void => {});\n\
             }\n",
        ),
        (
            "Map.groupBy",
            "`Map.groupBy` callback type declares 1 parameter(s); got 2",
            "export function main(): void {\n\
               Map.groupBy([1], (value: i32, index: i32): i32 => value + index);\n\
             }\n",
        ),
    ] {
        let err = check_one(source).unwrap_err();
        assert_eq!(err[0].code, RuleCode::S014, "{surface}");
        assert!(
            err[0].message.contains(expected_text),
            "{surface}: {}",
            err[0].message
        );
    }
}

#[test]
fn capturing_lambda_may_not_capture_assigned_locals() {
    let source = "export function main(): void { let n:i32=1; const f=(x:i32):i32=>x+n; n=2; print(`${f(1)}`); }";
    check_one(source).expect("called lambda");
    let leaving = source.replace(
        "print(`${f(1)}`);",
        "const fs:((x:i32)=>i32)[]=[f]; print(`${fs[0](1)}`);",
    );
    let err = check_one(&leaving).unwrap_err();
    assert_eq!(err[0].code, RuleCode::S009);
}

#[test]
fn member_access_on_nullable_without_narrowing_is_s011() {
    let err = check_one(
        "class C { x: i32; constructor() { this.x = 1; } }\nfunction f(c: C | null): i32 {\n  return c.x;\n}\nexport function main(): void {\n  print(`${f(null)}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S011);
    assert_eq!(err[0].pos.line, 3);
}

#[test]
fn two_file_program_with_import_checks_clean() {
    let module = check_program(&[
        SourceFile::entry(
            "main.ts",
            "import { double } from \"./util\";\nexport function main(): void {\n  print(`${double(2)}`);\n}\n",
        ),
        SourceFile::new(
            "util.ts",
            "export function double(x: i32): i32 {\n  return x * 2;\n}\n",
        ),
    ])
    .expect("clean two-file check");
    assert_eq!(module.functions.len(), 2);
}

#[test]
fn value_class_is_nominal_and_marked_value() {
    let module = check_one(
        "@ValueType\nclass V { x: f32; constructor(x: f32) { this.x = x; } }\nexport function main(): void {\n  const v: V = new V(1.0);\n  print(`${v.x}`);\n}\n",
    )
    .expect("clean");
    assert_eq!(module.classes.len(), 2);
    assert!(module.classes[1].is_value);
    assert_eq!(module.classes[1].fields[0].ty, Type::F32);
}

#[test]
fn fixed_array_length_mismatch_is_rejected() {
    let err = check_one(
        "const xs: FixedArray<f32, 4> = [1.0, 2.0, 3.0];\nexport function main(): void {\n  print(`${xs[0]}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert!(err[0].message.contains("FixedArray"));
}

#[test]
fn fixed_array_literal_constructs_with_matching_length() {
    let module = check_one(
        "export function main(): void {\n  const xs: FixedArray<i32, 3> = [1, 2, 3];\n  print(`${xs[2]}`);\n}\n",
    )
    .expect("clean");
    let hir::Stmt::Let { ty, .. } = &module.functions[0].body[0] else {
        panic!("expected let");
    };
    assert_eq!(*ty, Type::FixedArray(Box::new(Type::I32), 3));
}

#[test]
fn const_rebinding_is_rejected_but_field_writes_are_not() {
    // Q17: `const` blocks rebinding only.
    let err = check_one("export function main(): void {\n  const x: i32 = 1;\n  x = 2;\n}\n")
        .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert!(err[0].message.contains("rebind"));

    check_one(
        "@ValueType\nclass V { x: f32; constructor(x: f32) { this.x = x; } }\nexport function main(): void {\n  const v: V = new V(1.0);\n  v.x = 2.0;\n  print(`${v.x}`);\n}\n",
    )
    .expect("field writes through const value bindings are legal");
}

#[test]
fn mixed_width_bitwise_requires_as() {
    // Q18.
    let err = check_one(
        "export function main(): void {\n  const a: u64 = 1;\n  const b: u32 = 2;\n  const c: u64 = a | b;\n  print(`${c}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S007);
    assert!(err[0].message.contains("mixed-type bitwise"));
    assert!(!err[0].message.contains("arithmetic"));

    check_one(
        "export function main(): void {\n  const a: u64 = 1;\n  const b: u32 = 2;\n  const c: u64 = a | (b as u64);\n  print(`${c}`);\n}\n",
    )
    .expect("same-width bitwise after `as` is legal");
}

#[test]
fn literal_and_nonliteral_shift_counts_are_accepted() {
    check_one(
        "export function main(): void {\n  const one: u8 = 1;\n  const x: u8 = one << 8;\n  print(`${x}`);\n}\n",
    )
    .expect("literal shift amounts are masked at runtime");

    check_one(
        "export function main(): void {\n  const one: u8 = 1;\n  const amount: u8 = 8;\n  const x: u8 = one << amount;\n  print(`${x}`);\n}\n",
    )
    .expect("nonliteral shift amounts are masked at runtime");
}

#[test]
fn returning_a_local_holding_a_capturing_lambda_owns_environment() {
    check_one("function make(): (x: i32) => i32 {\n  const k: i32 = 1;\n  const f: (x: i32) => i32 = (x: i32): i32 => x + k;\n  return f;\n}\nexport function main(): void {\n  print(`${make()(1)}`);\n}\n").expect("compiler.md §274 accepts the owned environment");
}

#[test]
fn enum_casts_to_integer_but_not_the_reverse() {
    let module = check_one(
        "enum E { A = 1 }\nexport function main(): void {\n  const e: E = E.A;\n  print(`${e as i32}`);\n}\n",
    )
    .expect("enum to integer cast is legal");
    assert_eq!(module.enums.len(), 1);

    let err = check_one(
        "enum E { A = 1 }\nexport function main(): void {\n  const e: E = 1 as E;\n  print(`${e as i32}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
}

/// compiler.md §415 rule 1: non-nullable optional types are accepted.
#[test]
fn optional_parameters_of_non_nullable_types() {
    check_one("function f(x?: i32): void {}\nexport function main(): void { f(); }\n")
        .unwrap_or_else(|errors| panic!("{errors:?}"));
    check_one("function f(x?: string): void {}\nexport function main(): void { f(); }\n")
        .expect("optional string");
}

#[test]
fn narrowing_is_invalidated_by_reassignment() {
    let err = check_one(
        "class C { x: i32; constructor() { this.x = 1; } }\nexport function main(): void {\n  let c: C | null = new C();\n  if (c !== null) {\n    print(`${c.x}`);\n  }\n  c = null;\n  print(`${c.x}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S011);
    assert_eq!(err[0].pos.line, 8);
}

#[test]
fn context_free_takes_a_reference_instance_and_rejects_a_value_class() {
    check_one(
        "class C { x: i32; constructor() { this.x = 1; } }\nexport function main(): void {\n  const c: C = new C();\n  Context.free(c);\n}\n",
    )
    .expect("reference instances cross into `object`");

    let err = check_one(
        "@ValueType\nclass V { x: i32; constructor() { this.x = 1; } }\nexport function main(): void {\n  const v: V = new V();\n  Context.free(v);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
}

/// compiler.md §358 rules 1, 5, and 8: a dynamic array of an uncounted
/// element type is accepted. A nullable array, a `FixedArray`, and a
/// string stay S100. A counted element type is S014, also through the
/// instance of a generic function (§143 rule 2a).
#[test]
fn context_free_takes_an_uncounted_dynamic_array() {
    for (element, value) in [("i32", "[1, 2]"), ("string", "[\"a\"]"), ("C", "[new C()]")] {
        check_one(&format!(
            "class C {{ x: i32 = 1; }}\nexport function main(): void {{\n  const a: {element}[] = {value};\n  Context.free(a);\n}}\n"
        ))
        .unwrap_or_else(|error| panic!("{element}[]: {error:?}"));
    }
    check_one(
        "function release<T>(values: T[]): void { Context.free(values); }\nexport function main(): void {\n  release<i32>([1]);\n}\n",
    )
    .expect("an uncounted instance of a generic array is accepted");
    // The nullable function type itself is valid. Only the free call rejects it.
    check_one("function release(a: (() => i32) | null): void {} export function main(): void {}")
        .expect("a nullable function parameter is valid without Context.free");
    // A parameter keeps its declared type; a `const` local narrows.
    for ty in [
        "i32[] | null",
        "FixedArray<i32, 2>",
        "string",
        "(() => i32) | null",
    ] {
        let err = check_one(&format!(
            "function release(a: {ty}): void {{\n  Context.free(a);\n}}\nexport function main(): void {{}}\n"
        ))
        .unwrap_err();
        assert_eq!(err[0].code, RuleCode::S100, "{ty}: {err:?}");
        assert_eq!(err[0].pos.line, 2, "{ty}");
    }
    let err = check_one(
        "async function job(): Promise<void> {}\nexport async function main(): Promise<void> {\n  const jobs: Promise<void>[] = [job()];\n  Context.free(jobs);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(
        err[0].message.contains("counted type `Promise<void>`")
            && err[0].message.contains("last holder"),
        "{}",
        err[0].message
    );
    // The diagnostic of a generator array states the release rule only,
    // with no hint of the array methods.
    let err = check_one(
        "function* gen(): Generator<i32> { yield 1; }\nexport function main(): void {\n  const gs: Generator<i32>[] = [gen()];\n  Context.free(gs);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014, "{err:?}");
    assert_eq!(
        err[0].message,
        "`Context.free` cannot release an array of the counted type `Generator<i32>`; \
         the last holder of the array releases it (§171)"
    );
    let err = check_one(
        "async function job(): Promise<void> {}\nfunction release<T>(values: T[]): void { Context.free(values); }\nexport async function main(): Promise<void> {\n  release<Promise<void>>([job()]);\n}\n",
    )
    .unwrap_err();
    assert!(
        err.iter().any(|error| error.code == RuleCode::S014
            && error.message.contains("counted type `Promise<void>`")),
        "{err:?}"
    );
}

#[test]
fn context_namespace_is_neither_a_value_nor_a_class() {
    let value_err =
        check_one("export function main(): void {\n  const value = Context;\n}\n").unwrap_err();
    assert_eq!(value_err[0].code, RuleCode::S014);
    assert_eq!(
        value_err[0].message,
        "`Context` is an ambient namespace, not a value; use \
         `Context.collect()`, `Context.free(value)`, or await \
         `Context.suspend()` (Q6/Q7/Q34)"
    );

    let construct_err =
        check_one("export function main(): void {\n  const value = new Context();\n}\n")
            .unwrap_err();
    assert_eq!(construct_err[0].code, RuleCode::S100);
    assert_eq!(construct_err[0].message, "unknown class `Context`");
}

/// `compiler.md` §353 rule 6: no script form reads the statistics of the
/// collections. Each spelling is outside the Context subset. The firing
/// control is `Context.collect()` in the same shape.
#[test]
fn context_has_no_member_that_reads_the_collection_stats() {
    check_one("export function main(): void {\n  Context.collect();\n}\n")
        .expect("the control checks");
    for member in [
        "collectionStats",
        "collection_stats",
        "resetCollectionStats",
    ] {
        let err = check_one(&format!(
            "export function main(): void {{\n  Context.{member}();\n}}\n"
        ))
        .unwrap_err();
        assert_eq!(err[0].code, RuleCode::S014, "{member}");
        assert_eq!(
            err[0].message,
            format!("`Context.{member}` is outside the accepted Context subset (Q6/Q7/Q34)")
        );
    }
}

// ----- checker regression tests -----

#[test]
fn m1_enum_implicit_value_overflow_is_s008_not_a_panic() {
    let err = check_one(
        "enum E { A = 2147483647, B }\nexport function main(): void {\n  print(`${E.A as i32}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S008);
    assert!(
        err[0].message.contains("B"),
        "message names the member: {}",
        err[0].message
    );
}

#[test]
fn m2a_push_of_a_capturing_lambda_owns_environment() {
    check_one("export function main(): void {\n  const k: i32 = 1;\n  const f: (x: i32) => i32 = (x: i32): i32 => x + k;\n  const xs: ((x: i32) => i32)[] = [];\n  xs.push(f);\n}\n").expect("compiler.md §274 accepts the owned environment");
}

#[test]
fn m2b_array_literals_accept_capturing_lambdas_in_every_context() {
    check_one("export function main(): void {\n  const k: i32 = 1;\n  const fs = [(x: i32): i32 => x + k];\n  print(`${fs[0](1)}`);\n}\n").expect("compiler.md §274 accepts the owned environment");
    check_one("export function main(): void {\n  const k: i32 = 1;\n  const fs: FixedArray<(x: i32) => i32, 1> = [(x: i32): i32 => x + k];\n  print(`${fs[0](1)}`);\n}\n").expect("compiler.md §274 accepts the owned environment");
}

#[test]
fn m2b_returning_a_local_bound_to_a_capturing_array_literal_owns_environment() {
    check_one("function make(): ((x: i32) => i32)[] {\n  const k: i32 = 1;\n  const fs = [(x: i32): i32 => x + k];\n  return fs;\n}\nexport function main(): void {\n  print(`${make()[0](1)}`);\n}\n").expect("compiler.md §274 accepts the owned environment");
}

#[test]
fn m2c_returning_a_conditional_over_capturing_lambdas_owns_environment() {
    check_one("function pick(flag: boolean): (x: i32) => i32 {\n  const a: i32 = 1;\n  const f: (x: i32) => i32 = (x: i32): i32 => x + a;\n  const g: (x: i32) => i32 = (x: i32): i32 => x - a;\n  return flag ? f : g;\n}\nexport function main(): void {\n  print(`${pick(true)(1)}`);\n}\n").expect("compiler.md §274 accepts the owned environment");
}

#[test]
fn m3_missing_return_path_is_s100_at_the_function() {
    let err = check_one(
        "function f(flag: boolean): i32 {\n  if (flag) {\n    return 1;\n  }\n}\nexport function main(): void {\n  print(`${f(true)}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert!(err[0].message.contains("return"));
    assert_eq!(err[0].pos.line, 1);
}

#[test]
fn m3_all_return_shapes_check_clean() {
    // if/else with both arms returning.
    check_one(
        "function f(flag: boolean): i32 {\n  if (flag) {\n    return 1;\n  } else {\n    return 2;\n  }\n}\nexport function main(): void {\n  print(`${f(true)}`);\n}\n",
    )
    .expect("if/else return");
    // Infinite loop with no break never falls through.
    check_one(
        "function f(): i32 {\n  while (true) {\n    return 1;\n  }\n}\nexport function main(): void {\n  print(`${f()}`);\n}\n",
    )
    .expect("while(true) return");
}

#[test]
fn m3_while_true_with_break_does_not_count_as_returning() {
    let err = check_one(
        "function f(flag: boolean): i32 {\n  while (true) {\n    if (flag) {\n      return 1;\n    }\n    break;\n  }\n}\nexport function main(): void {\n  print(`${f(true)}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert!(err[0].message.contains("return"));
}

#[test]
fn m3_lambda_block_bodies_need_all_paths_to_return() {
    let err = check_one(
        "export function main(): void {\n  const f: (x: i32) => i32 = (x: i32): i32 => {\n    if (x > 0) {\n      return x;\n    }\n  };\n  print(`${f(1)}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert!(err[0].message.contains("return"));
}

#[test]
fn minor1_update_operators_respect_const_bindings() {
    let err = check_one(
        "export function main(): void {\n  const x: i32 = 1;\n  x++;\n  print(`${x}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert!(err[0].message.contains("rebind"));
}

#[test]
fn minor2_user_written_object_annotations_are_s011() {
    let err = check_one("let o: object | null = null;\n").unwrap_err();
    assert_eq!(err[0].code, RuleCode::S011);

    let err =
        check_one("function f(o: object): void {}\nexport function main(): void {}\n").unwrap_err();
    assert_eq!(err[0].code, RuleCode::S011);

    // The ambient `Context.free(value: object)` stays callable.
    check_one(
        "class C { x: i32; constructor() { this.x = 1; } }\nexport function main(): void {\n  const c: C = new C();\n  Context.free(c);\n}\n",
    )
    .expect("ambient object parameter unaffected");
}

#[test]
fn cross_file_class_names_have_distinct_identities() {
    let module = check_program(&[
        SourceFile::entry("api.ts", ""),
        SourceFile::new(
            "a.ts",
            "export class C { x: i32 = 1; }\nexport function main(): void {}\n",
        ),
        SourceFile::new("b.ts", "export class C { x: i32 = 1; }\n"),
    ])
    .expect("independent class declarations");
    let classes: Vec<_> = module.classes.iter().filter(|c| c.name == "C").collect();
    assert_eq!(classes.len(), 2);
    assert_eq!(classes[0].pos.file, "a.ts");
    assert_eq!(classes[1].pos.file, "b.ts");
}

#[test]
fn minor4_fixed_array_length_beyond_u32_is_s008() {
    let err = check_one(
        "function f(xs: FixedArray<i32, 4294967296>): void {}\nexport function main(): void {}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S008);
    assert!(err[0].message.contains("FixedArray length"));
}

// ----- Date (stdlib.md §3, Q20) -----

#[test]
fn date_round_trip_program_checks_clean_with_nominal_types() {
    let module = check_one(
        "export function main(): void {\n  const d: Date = new Date(Date.UTC(2020, 0, 2));\n  const t: i64 = d.getTime();\n  print(`${t},${d.getUTCFullYear()}`);\n  print(d.toISOString());\n}\n",
    )
    .expect("clean");
    let hir::Stmt::Let { ty, .. } = &module.functions[0].body[0] else {
        panic!("expected let");
    };
    assert_eq!(*ty, Type::Date);
    // getTime folds to the receiver retyped i64 — no call survives.
    let hir::Stmt::Let { ty, init, .. } = &module.functions[0].body[1] else {
        panic!("expected let");
    };
    assert_eq!(*ty, Type::I64);
    assert!(
        matches!(init.kind, hir::ExprKind::Local(..)),
        "getTime must fold to the receiver, got {:?}",
        init.kind
    );
}

#[test]
fn date_utc_normalizes_missing_trailing_arguments_to_defaults() {
    let module = check_one(
        "export function main(): void {\n  const t: i64 = Date.UTC(2020, 0);\n  print(`${t}`);\n}\n",
    )
    .expect("clean");
    let hir::Stmt::Let { init, .. } = &module.functions[0].body[0] else {
        panic!("expected let");
    };
    let hir::ExprKind::Call { callee, args, .. } = &init.kind else {
        panic!("expected a call");
    };
    assert_eq!(*callee, hir::Callee::Date(hir::DateFn::Utc));
    assert_eq!(args.len(), 7, "the runtime signature is always 7-argument");
    // day defaults to 1, the time components to 0.
    let values: Vec<i64> = args
        .iter()
        .skip(2)
        .map(|a| match a.kind {
            hir::ExprKind::Int(v) => v,
            ref other => panic!("expected an int default, got {other:?}"),
        })
        .collect();
    assert_eq!(values, vec![1, 0, 0, 0, 0]);
}

#[test]
fn date_is_not_interchangeable_with_i64() {
    // i64 → Date needs `new Date(ms)`.
    let err = check_one(
        "export function main(): void {\n  const d: Date = 0;\n  print(d.toISOString());\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    // Date → i64 needs `getTime()`.
    let err = check_one(
        "export function main(): void {\n  const d: Date = new Date(0);\n  const t: i64 = d;\n  print(`${t}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
}

#[test]
fn date_equality_is_s014_with_the_gettime_hint() {
    let err = check_one(
        "export function main(): void {\n  const a: Date = new Date(0);\n  const b: Date = new Date(0);\n  if (a === b) {\n    print(\"same\");\n  }\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(
        err[0].message.contains("getTime"),
        "message: {}",
        err[0].message
    );
    // Relational comparison is the same rejection.
    let err = check_one(
        "export function main(): void {\n  const a: Date = new Date(0);\n  const b: Date = new Date(1);\n  if (a < b) {\n    print(\"before\");\n  }\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
}

#[test]
fn date_nullable_union_is_s011() {
    let err = check_one("let d: Date | null = null;\n").unwrap_err();
    assert_eq!(err[0].code, RuleCode::S011);
}

#[test]
fn date_as_a_value_and_static_member_reads_are_s014() {
    let err = check_one("export function main(): void {\n  const d = Date;\n}\n").unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    let err = check_one("export function main(): void {\n  const f = Date.now;\n}\n").unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    let err =
        check_one("export function main(): void {\n  const t: i64 = Date.parse(\"2020\");\n}\n")
            .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(err[0].message.contains("parse"));
}

#[test]
fn a_user_class_named_date_shadows_the_builtin() {
    // Same rule as Math: program declarations win. The user class's
    // own constructor and methods apply, including local-sounding
    // names the ambient subset would reject.
    let module = check_one(
        "class Date { ms: i32;\n  constructor(ms: i32) { this.ms = ms; }\n  getFullYear(): i32 { return 1970; }\n}\nexport function main(): void {\n  const d: Date = new Date(3);\n  print(`${d.getFullYear()},${d.ms}`);\n}\n",
    )
    .expect("shadowing class checks clean");
    assert_eq!(module.classes.len(), 2);
    assert_eq!(module.classes[1].name, "Date");
}

#[test]
fn a_function_local_const_named_date_shadows_the_builtin_ctor() {
    // Stock tsc rejects this (TS2351: the local i32 is not
    // constructable); the ambient constructor must not apply once a
    // function-local binding shadows the name.
    let err = check_one(
        "export function main(): void {\n  const Date: i32 = 5;\n  const d = new Date(1);\n  print(`${Date}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert_eq!(
        err[0].message,
        "`Date` names a local value here, not a class"
    );
    assert_eq!(err[0].pos.line, 3);
}

#[test]
fn a_function_local_let_named_date_shadows_the_builtin_ctor() {
    let err = check_one(
        "export function main(): void {\n  let Date: i32 = 5;\n  Date += 1;\n  const d = new Date(1);\n  print(`${Date}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert_eq!(
        err[0].message,
        "`Date` names a local value here, not a class"
    );
    assert_eq!(err[0].pos.line, 4);
}

#[test]
fn a_parameter_named_date_shadows_the_builtin_ctor() {
    let err = check_one(
        "function f(Date: i32): i32 {\n  const d = new Date(1);\n  return Date;\n}\nexport function main(): void {\n  print(`${f(1)}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert_eq!(
        err[0].message,
        "`Date` names a local value here, not a class"
    );
    assert_eq!(err[0].pos.line, 2);
}

#[test]
fn r34_context_bytes_call_keeps_the_explicit_type_in_hir() {
    let module = check_one(
        "@ValueType\nclass Word { value: u32 = 0; }\nexport function main(): void {\n  const word: Word = new Word();\n  const bytes: u8[] = Context.bytesOf<Word>(word);\n  print(`${bytes.length}`);\n}\n",
    )
    .expect("Context.bytesOf must check");
    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("main function");
    let hir::Stmt::Let { init, .. } = &main.body[1] else {
        panic!("expected bytes local");
    };
    assert!(matches!(
        &init.kind,
        hir::ExprKind::Call {
            callee: hir::Callee::ContextBytes {
                function: hir::ContextBytesFn::BytesOf,
                ty: Type::Class(_),
            },
            ..
        }
    ));
}

#[test]
fn r34_boundary_string_field_is_s100_with_the_field_name() {
    let diagnostics = check_program(&[
        SourceFile::ambient(
            "record.d.ts",
            "declare class Record { label: string; serial: u32; constructor(label: string, serial: u32); }\n",
        ),
        SourceFile::new(
            "test.ts",
            "export function main(): void {\n  const record: Record = new Record(\"x\", 1);\n  Context.bytesOf<Record>(record);\n}\n",
        ),
    ])
    .expect_err("boundary storage must be rejected");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert_eq!(
        diagnostics[0].message,
        "`Context.bytesOf<T>` cannot use `Record`; field `label` has unsupported type `string` (its storage type is not eligible)"
    );
}

#[test]
fn r34_missing_type_argument_is_s014() {
    let diagnostics = check_one(
        "@ValueType\nclass Word { value: u32 = 0; }\nexport function main(): void {\n  const word: Word = new Word();\n  Context.bytesOf(word);\n}\n",
    )
    .expect_err("the type argument must be explicit");
    assert_eq!(diagnostics[0].code, RuleCode::S014);
    assert_eq!(
        diagnostics[0].message,
        "`Context.bytesOf<T>` takes exactly one type argument"
    );
}

#[test]
fn same_shaped_classes_do_not_substitute() {
    let err = check_one(
        "class A { x: i32 = 1; }\nclass B { x: i32 = 1; }\nfunction f(a: A): i32 { return a.x; }\nexport function main(): void {\n  const b: B = new B();\n  print(`${f(b)}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S005);
}

/// One rejected binding pattern in each position that accepts a
/// pattern (compiler.md §107.1), plus the three positions that
/// reject every pattern (§107.5): a module-level declaration, a
/// mirror `declare const`, and an assignment target.
const PATTERN_POSITIONS: &[(&str, &str)] = &[
    (
        "declaration",
        "export function main(): void {\n  const xs: i32[] = [1, 2];\n  const [a, ...b] = xs;\n  print(`${a} ${b.length}`);\n}\n",
    ),
    (
        "field declaration",
        "class P { x: i32 = 1; }\nexport function main(): void {\n  const p: P = new P();\n  const { x, ...rest } = p;\n  print(`${x}`);\n}\n",
    ),
    (
        "free-function parameter",
        "function take([a, ...b]: i32[]): i32 { return a + b.length; }\nexport function main(): void {\n  print(`${take([1, 2])}`);\n}\n",
    ),
    (
        "method parameter",
        "class Box {\n  sum([a, ...b]: i32[]): i32 { return a + b.length; }\n}\nexport function main(): void {\n  print(`${new Box().sum([1, 2])}`);\n}\n",
    ),
    (
        "static method parameter",
        "class Box {\n  static sum([a, ...b]: i32[]): i32 { return a + b.length; }\n}\nexport function main(): void {\n  print(`${Box.sum([1, 2])}`);\n}\n",
    ),
    (
        "lambda parameter",
        "export function main(): void {\n  const f = ([a, ...b]: i32[]): i32 => a + b.length;\n  print(`${f([1, 2])}`);\n}\n",
    ),
    (
        "constructor parameter",
        "class Box {\n  total: i32;\n  constructor([a, ...b]: i32[]) { this.total = a + b.length; }\n}\nexport function main(): void {\n  print(`${new Box([1, 2]).total}`);\n}\n",
    ),
    (
        "for-of binding",
        "export function main(): void {\n  const xss: i32[][] = [[1, 2]];\n  for (const [a, ...b] of xss) {\n    print(`${a} ${b.length}`);\n  }\n}\n",
    ),
    (
        "module-level declaration",
        "const xs: i32[] = [1, 2];\nconst [a, b] = xs;\nexport function main(): void {\n  print(`${a} ${b}`);\n}\n",
    ),
    (
        "ambient declaration",
        "declare const [a, b]: i32[];\nexport function main(): void {\n  print(`${a} ${b}`);\n}\n",
    ),
    (
        "assignment target",
        "export function main(): void {\n  const xs: i32[] = [1, 2];\n  let a: i32 = 0;\n  let b: i32 = 0;\n  [a, b] = xs;\n  print(`${a} ${b}`);\n}\n",
    ),
];

#[test]
fn a_rejected_pattern_reports_one_diagnostic_in_every_position() {
    let mut counts = Vec::new();
    for (position, source) in PATTERN_POSITIONS {
        let diagnostics =
            check_one(source).expect_err("a rest element in a pattern stays rejected");
        if diagnostics.len() != 1 {
            let messages: Vec<&str> = diagnostics
                .iter()
                .map(|diagnostic| diagnostic.message.as_str())
                .collect();
            counts.push(format!("{position}: {} — {messages:?}", diagnostics.len()));
        }
    }
    assert!(
        counts.is_empty(),
        "a rejected pattern must report one time:\n{}",
        counts.join("\n")
    );
}

/// The count above is a real measurement: two rejected patterns in
/// one program report two times.
#[test]
fn two_rejected_patterns_report_two_diagnostics() {
    let diagnostics = check_one(
        "export function main(): void {\n  const xs: i32[] = [1, 2];\n  const [a, ...b] = xs;\n  const [c, ...d] = xs;\n  print(`${a} ${b.length} ${c} ${d.length}`);\n}\n",
    )
    .expect_err("both patterns stay rejected");
    assert_eq!(diagnostics.len(), 2);
}

#[test]
fn a_binding_pattern_binds_in_every_accepted_position() {
    for source in [
        "export function main(): void {\n  const xs: i32[] = [1, 2];\n  const [a, b] = xs;\n  print(`${a} ${b}`);\n}\n",
        "class P { x: i32 = 1; }\nexport function main(): void {\n  const { x } = new P();\n  print(`${x}`);\n}\n",
        "function take([a, b]: i32[]): i32 { return a + b; }\nexport function main(): void {\n  print(`${take([1, 2])}`);\n}\n",
        "class Box {\n  sum([a, b]: i32[]): i32 { return a + b; }\n}\nexport function main(): void {\n  print(`${new Box().sum([1, 2])}`);\n}\n",
        "export function main(): void {\n  const f = ([a, b]: i32[]): i32 => a + b;\n  print(`${f([1, 2])}`);\n}\n",
        "class Box {\n  total: i32;\n  constructor([a, b]: i32[]) { this.total = a + b; }\n}\nexport function main(): void {\n  print(`${new Box([1, 2]).total}`);\n}\n",
        "export function main(): void {\n  const xss: i32[][] = [[1, 2]];\n  for (const [a, b] of xss) {\n    print(`${a} ${b}`);\n  }\n}\n",
    ] {
        check_one(source).unwrap_or_else(|diagnostics| {
            panic!("{source}\nrejected: {:?}", diagnostics[0].message)
        });
    }
}

#[test]
fn a_pattern_source_of_another_shape_names_the_shape_it_reads() {
    let diagnostics = check_one(
        "export function main(): void {\n  const text: string = \"ab\";\n  const [first, second] = text;\n  print(`${first} ${second}`);\n}\n",
    )
    .expect_err("a string is not an array source");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(
        diagnostics[0]
            .message
            .contains("`T[]` or a `FixedArray<T, N>`")
            && diagnostics[0].message.contains("`string`"),
        "{}",
        diagnostics[0].message
    );
}

#[test]
fn a_boundary_signature_rejects_a_binding_pattern_parameter() {
    let diagnostics = check_program(&[
        SourceFile::ambient(
            "boundary.d.ts",
            "// @subscript-c-header include=\"host.h\"\n\
             declare function hostTake([first, second]: i32[]): void;\n",
        ),
        SourceFile::new(
            "test.ts",
            "export function main(): void { print(\"ok\"); }\n",
        ),
    ])
    .expect_err("a boundary signature holds no entry prologue");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(
        diagnostics[0].message.contains("parameter pattern"),
        "{}",
        diagnostics[0].message
    );
}

#[test]
fn a_read_before_a_pattern_declaration_names_the_order() {
    let diagnostics = check_one(
        "export function main(): void {\n  const xs: i32[] = [1, 2];\n  print(`${a}`);\n  const [a, b] = xs;\n  print(`${b}`);\n}\n",
    )
    .expect_err("a read before the pattern is rejected");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(
        diagnostics[0]
            .message
            .contains("read before its declaration"),
        "{}",
        diagnostics[0].message
    );
}

#[test]
fn a_pattern_evaluates_its_source_one_time() {
    let module = check_one(
        "function made(): i32[] {\n  print(\"made\");\n  return [1, 2];\n}\nexport function main(): void {\n  const [a, b] = made();\n  print(`${a} ${b}`);\n}\n",
    )
    .expect("the pattern binds");
    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("main");
    let calls = main
        .body
        .iter()
        .filter(|statement| match statement {
            hir::Stmt::Let { init, .. } => matches!(init.kind, hir::ExprKind::Call { .. }),
            _ => false,
        })
        .count();
    assert_eq!(calls, 1, "the source must be called one time");
}
