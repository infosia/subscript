//! Tests Q22 and Q27 array method types, callbacks, and diagnostics.
use super::*;

#[test]
fn array_methods_type_and_normalize_optional_arguments() {
    // stdlib.md §9: every accepted method resolves to a Callee::Arr
    // intrinsic with the receiver first; the optional arguments are
    // normalized at check time (join separator -> ",",
    // slice/fill/copyWithin end -> the END_SENTINEL) so each runtime
    // symbol has a fixed arity; map's `U` is inferred from the
    // closure.
    let module = check_one(
        "export function main(): void {\n  const xs: i32[] = [1, 2, 3];\n  const i: i32 = xs.indexOf(2);\n  const s: string = xs.join();\n  const sl: i32[] = xs.slice(1);\n  const fl: i32[] = xs.fill(0);\n  const m: string[] = xs.map((v: i32) => `${v}`);\n  const r: string = xs.reduce((acc: string, v: i32): string => acc + `${v}`, \"#\");\n  const rr: string = xs.reduceRight((acc: string, v: i32): string => acc + `${v}`, \"#\");\n  const sp: i32[] = xs.splice(0, 1);\n  const sh: i32 = xs.shift();\n  const us: i32 = xs.unshift(0);\n  const cw: i32[] = xs.copyWithin(0, 1);\n  print(`${i}${s}${sl.length}${fl.length}${m.length}${r}${rr}${sp.length}${sh}${us}${cw.length}`);\n}\n",
    )
    .expect("clean check");
    let mut found = Vec::new();
    fn walk(e: &hir::Expr, found: &mut Vec<(hir::ArrFn, usize, Type)>) {
        if let hir::ExprKind::Call { callee, args, .. } = &e.kind {
            if let hir::Callee::Arr(f) = callee {
                found.push((*f, args.len(), e.ty.clone()));
            }
            for a in args {
                walk(a, found);
            }
        }
    }
    for s in &module.functions[0].body {
        match s {
            hir::Stmt::Let { init, .. } => walk(init, &mut found),
            hir::Stmt::Expr(e) => walk(e, &mut found),
            _ => {}
        }
    }
    let get = |f: hir::ArrFn| {
        found
            .iter()
            .find(|(g, _, _)| *g == f)
            .unwrap_or_else(|| panic!("no Callee::Arr({}) call", f.name()))
            .clone()
    };
    assert_eq!(get(hir::ArrFn::IndexOf).1, 3); // recv + needle + from
    assert_eq!(get(hir::ArrFn::Join).1, 2); // recv + defaulted ","
    assert_eq!(get(hir::ArrFn::Slice).1, 3); // recv + start + end
    assert_eq!(get(hir::ArrFn::Fill).1, 4); // recv + x + start + end
                                            // map's U is inferred from the closure: string[].
    assert_eq!(get(hir::ArrFn::Map).2, Type::Array(Box::new(Type::Str)));
    // reduce's result is the init's type.
    assert_eq!(get(hir::ArrFn::Reduce).2, Type::Str);
    assert_eq!(get(hir::ArrFn::Reduce).1, 3); // recv + callback + init
    assert_eq!(get(hir::ArrFn::ReduceRight).2, Type::Str);
    assert_eq!(get(hir::ArrFn::ReduceRight).1, 3);
    assert_eq!(get(hir::ArrFn::Splice).1, 3); // recv + start + deleteCount
    assert_eq!(get(hir::ArrFn::Shift).1, 1); // receiver only
    assert_eq!(get(hir::ArrFn::Unshift).1, 2); // recv + value
    assert_eq!(get(hir::ArrFn::CopyWithin).1, 4); // recv + target + start + end
}

#[test]
fn rejected_array_member_is_s014_naming_the_member() {
    for (member, call, q_rule) in [
        ("sort", "xs.sort()", "Q22"),
        (
            "reduce",
            "xs.reduce((acc: i32, v: i32): i32 => acc + v)",
            "Q22",
        ),
        ("find", "xs.find((v: i32): boolean => v > 1)", "Q22"),
        ("findLast", "xs.findLast((v: i32): boolean => v > 1)", "Q22"),
        ("flat", "xs.flat()", "Q22"),
        ("keys", "xs.keys()", "Q30"),
    ] {
        let err = check_one(&format!(
            "export function main(): void {{\n  const xs: i32[] = [1, 2, 3];\n  {call};\n}}\n"
        ))
        .unwrap_err();
        assert_eq!(err[0].code, RuleCode::S014, "{member}");
        assert!(
            err[0].message.contains(member),
            "{member}: {}",
            err[0].message
        );
        assert!(
            err[0].message.contains(q_rule),
            "{member}: {}",
            err[0].message
        );
    }
}

#[test]
fn array_callbacks_accept_the_q27_index_arity() {
    check_one(
        "function indexedMap(v: i32, i: i32): i32 { return v + i; }\n\
         export function main(): void {\n\
           const xs: i32[] = [1, 2, 3];\n\
           xs.forEach((v: i32, i: i32): void => { print(`${v}:${i}`); });\n\
           const m: i32[] = xs.map(indexedMap);\n\
           xs.filter((v: i32, i: i32): boolean => v > i);\n\
           xs.some((v: i32, i: i32): boolean => v === i);\n\
           xs.every((v: i32, i: i32): boolean => v > i);\n\
           xs.findIndex((v: i32, i: i32): boolean => v === i);\n\
           xs.reduce((acc: i32, v: i32, i: i32): i32 => acc + v + i, 0);\n\
           xs.reduceRight((acc: i32, v: i32, i: i32): i32 => acc + v + i, 0);\n\
           print(`${m.length}`);\n\
         }\n",
    )
    .expect("Q27 indexed Array callbacks check");
}

#[test]
fn fixed_array_callback_family_accepts_both_q27_arities_and_dynamic_results() {
    check_one(
        "function indexedMap(v: i32, i: i32): string { return `${i}:${v}`; }\n\
         export function main(): void {\n\
           const xs: FixedArray<i32, 3> = [1, 2, 3];\n\
           xs.forEach((v: i32): void => { print(`${v}`); });\n\
           xs.forEach((v: i32, i: i32): void => { print(`${i}:${v}`); });\n\
           const m1: i32[] = xs.map((v: i32): i32 => v * 2);\n\
           const m2: string[] = xs.map(indexedMap);\n\
           const f1: i32[] = xs.filter((v: i32): boolean => v > 1);\n\
           const f2: i32[] = xs.filter((v: i32, i: i32): boolean => v > i);\n\
           xs.some((v: i32): boolean => v === 2);\n\
           xs.some((v: i32, i: i32): boolean => v === i);\n\
           xs.every((v: i32): boolean => v > 0);\n\
           xs.every((v: i32, i: i32): boolean => v > i);\n\
           xs.findIndex((v: i32): boolean => v === 3);\n\
           xs.findIndex((v: i32, i: i32): boolean => v === i);\n\
           const r1: i32 = xs.reduce((a: i32, v: i32): i32 => a + v, 0);\n\
           const r2: string = xs.reduce((a: string, v: i32, i: i32): string => a + `${i}:${v}`, \"\");\n\
           const rr1: i32 = xs.reduceRight((a: i32, v: i32): i32 => a + v, 0);\n\
           const rr2: string = xs.reduceRight((a: string, v: i32, i: i32): string => a + `${i}:${v}`, \"\");\n\
           print(`${m1.length}${m2.length}${f1.length}${f2.length}${r1}${r2}${rr1}${rr2}`);\n\
         }\n",
    )
    .expect("Q27 FixedArray callback family checks");
}

#[test]
fn array_callback_container_parameter_is_s014_naming_c5() {
    let err = check_one(
        "export function main(): void {\n  const xs: i32[] = [1, 2, 3];\n  const m: i32[] = xs.map((v: i32, i: i32, arr: i32[]): i32 => v + i + arr.length);\n  print(`${m.length}`);\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(err[0].message.contains("container"));
    assert!(err[0].message.contains("C5"));
    assert!(err[0].message.contains("non-escaping-by-construction"));
    assert!(err[0].message.contains("Q27"));
}

#[test]
fn array_method_on_fixed_array_is_s014() {
    // Q27 adds only the callback family. Other checker-owned Array
    // methods remain dynamic-array-only.
    let err = check_one(
        "export function main(): void {\n  const xs: FixedArray<i32, 3> = [1, 2, 3];\n  print(xs.join(\",\"));\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(err[0].message.contains("dynamic-array-only"));
    assert!(err[0].message.contains("Q22/Q27"));
}

#[test]
fn push_and_pop_on_a_fixed_array_are_not_blamed_on_q22() {
    // `push` and `pop` are not Q22 Array methods. They are outside
    // `ambient::arr_method`, so the FixedArray error uses S018.
    for call in ["xs.push(4)", "xs.pop()"] {
        let err = check_one(&format!(
            "export function main(): void {{\n  const xs: FixedArray<i32, 3> = [1, 2, 3];\n  {call};\n}}\n"
        ))
        .unwrap_err();
        assert_eq!(err[0].code, RuleCode::S018, "{call}: {}", err[0].message);
        assert!(
            !err[0].message.contains("Q22"),
            "{call}: {}",
            err[0].message
        );
        assert!(
            err[0].message.contains("has no method"),
            "{call}: {}",
            err[0].message
        );
    }
}

#[test]
fn reduce_init_takes_its_contextual_type_from_the_callback() {
    // C4: the callback's annotated accumulator type is `init`'s
    // contextual type, so a plain literal init does not default to
    // `i32` and poison `U`.
    for (acc, cb) in [
        ("i64", "(a: i64, v: i32): i64 => a + (v as i64)"),
        ("f64", "(a: f64, v: i32): f64 => a + (v as f64)"),
        ("u32", "(a: u32, v: i32): u32 => a + (v as u32)"),
    ] {
        let src = format!(
            "export function main(): void {{\n  const xs: i32[] = [1, 2, 3];\n  const total: {acc} = xs.reduce({cb}, 0);\n  print(`${{total}}`);\n}}\n"
        );
        let module =
            check_one(&src).unwrap_or_else(|e| panic!("{acc} accumulator rejected: {e:?}"));
        assert_eq!(module.functions.len(), 1, "{acc}");
    }
}

#[test]
fn reduce_init_takes_its_type_from_a_function_value_callback() {
    // The same rule when the callback is a function value: its
    // declared accumulator type is `init`'s context.
    let src = "function add(acc: i64, v: i32): i64 {\n  return acc + (v as i64);\n}\nexport function main(): void {\n  const xs: i32[] = [1, 2, 3];\n  const total: i64 = xs.reduce(add, 0);\n  print(`${total}`);\n}\n";
    check_one(src).unwrap_or_else(|e| panic!("function-value callback rejected: {e:?}"));
}

#[test]
fn reduce_init_that_does_not_fit_the_accumulator_names_the_init() {
    // A genuine mismatch still errors — against the init, which is
    // the offending argument, not the callback.
    let err = check_one(
        "export function main(): void {\n  const xs: i32[] = [1, 2, 3];\n  const total: i64 = xs.reduce((a: i64, v: i32): i64 => a + (v as i64), \"x\");\n  print(`${total}`);\n}\n",
    )
    .unwrap_err();
    assert!(
        err[0].message.contains("`reduce` init"),
        "{}",
        err[0].message
    );
    assert_eq!(err[0].pos.line, 3);
}

#[test]
fn reduce_without_an_annotated_accumulator_still_types_from_the_init() {
    // An un-annotated arrow does not spell `U`; `init` gives it, and
    // contextual typing then flows to the callback.
    let module = check_one(
        "export function main(): void {\n  const xs: i32[] = [1, 2, 3];\n  const joined: string = xs.reduce((acc, v) => acc + `${v}`, \"#\");\n  print(joined);\n}\n",
    )
    .expect("clean check");
    assert_eq!(module.functions.len(), 1);
}

#[test]
fn array_callback_over_value_class_elements_is_s014() {
    // Value-class elements cannot cross the runtime->script element
    // boundary (stdlib.md §9); the checker gates them.
    let err = check_one(
        "@ValueType\nclass V { x: i32; constructor(x: i32) { this.x = x; } }\nexport function main(): void {\n  const xs: V[] = [new V(1)];\n  xs.forEach((v: V): void => {});\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(err[0].message.contains("Q22"));
}

#[test]
fn array_join_on_date_elements_is_s014() {
    // Date is not interpolatable (Q20); join follows the Q14 rules.
    let err = check_one(
        "export function main(): void {\n  const ds: Date[] = [new Date(0)];\n  print(ds.join(\",\"));\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S014);
    assert!(err[0].message.contains("join"));
}

#[test]
fn array_method_read_as_a_value_is_rejected() {
    let err = check_one("export function main(): void {\n  const xs: i32[] = [1];\n  xs.map;\n}\n")
        .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert!(err[0].message.contains("only be called"));
}

#[test]
fn unknown_array_member_keeps_the_surface_diagnostic() {
    let err = check_one(
        "export function main(): void {\n  const xs: i32[] = [1];\n  xs.frobnicate();\n}\n",
    )
    .unwrap_err();
    assert_eq!(err[0].code, RuleCode::S100);
    assert!(err[0].message.contains("Q22"), "{}", err[0].message);
}
