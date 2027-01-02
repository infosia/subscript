//! §433 rule 3: derive method coverage from the prelude and checker tables.
//! Cost: 150 checker calls in 0.104 seconds; no native compilation.

#[path = "corpus/nullable_methods.rs"]
mod nullable_methods;

use std::time::Instant;
use subscript_compiler::{
    check_program,
    hir::{ArrFn, MapFn},
    SourceFile,
};

#[test]
fn checker_methods_have_nullable_parity() {
    let started = Instant::now();
    let mut arrays = ArrFn::ALL
        .iter()
        .map(|m| m.name())
        .chain(["push", "pop", "toString"])
        .collect::<Vec<_>>();
    // method_call.rs matches push, pop, and toString directly. No separate table exists.
    let fixed = nullable_methods::prelude_methods("FixedArray");
    let mut maps = MapFn::ALL.iter().map(|m| m.name()).collect::<Vec<_>>();
    nullable_methods::include_prelude_methods(&mut arrays, "Array");
    nullable_methods::include_prelude_methods(&mut maps, "Map");
    nullable_methods::include_prelude_methods(&mut maps, "MapConstructor");
    let mut calls = 0;
    for (receiver, names) in [
        ("(E | null)[]", arrays),
        ("FixedArray<E | null, 2>", fixed),
        ("Map<string, E | null>", maps),
    ] {
        eprintln!("{receiver}: {} methods", names.len());
        for name in names {
            let is_map = receiver.starts_with("Map");
            let operation = if is_map {
                match name {
                    "Map" => "new Map<string, E | null>(xs)".to_string(),
                    "size" => "xs.size".to_string(),
                    "get" | "has" | "delete" => format!("xs.{name}(\"k\")"),
                    "getOr" | "set" => format!("xs.{name}(\"k\", null)"),
                    "clear" => "xs.clear()".to_string(),
                    "forEach" => "xs.forEach(x => { print(`${x === null}`); })".to_string(),
                    "groupBy" => "Map.groupBy(Array.of<E | null>(null), x => \"k\")".to_string(),
                    _ => panic!("no program for Map.{name}"),
                }
            } else {
                let args = match name {
                    "indexOf" | "lastIndexOf" | "includes" | "fill" | "push" | "unshift" => "null",
                    "slice" | "at" | "splice" => "0",
                    "copyWithin" => "0, 1",
                    "concat" => "xs",
                    "find" | "findLast" | "findLastIndex" | "findIndex" | "filter" | "some"
                    | "every" => "x => x === null",
                    "forEach" => "x => { print(`${x === null}`); }",
                    "map" => "x => x",
                    "flatMap" => "x => [x]",
                    "reduce" | "reduceRight" => "(acc, x) => acc + (x === null ? 1 : 0), 0",
                    "sort" => "(a, b) => 0",
                    "join" | "toString" | "pop" | "shift" | "reverse" => "",
                    _ => panic!("no program for Array.{name}"),
                };
                format!("xs.{name}({args})")
            };
            let rejected = if is_map {
                name == "get"
            } else if receiver.starts_with("FixedArray") {
                false
            } else {
                matches!(name, "find" | "findLast" | "join" | "toString")
            };
            parity(receiver, &operation, &mut calls, !rejected);
        }
    }
    for operation in ["print(xs[0])", "`${xs[0]}`", "xs[0] + \"x\""] {
        parity("(E | null)[]", operation, &mut calls, false);
    }
    eprintln!("nullable parity: {calls} checks in {:?}", started.elapsed());
}

fn parity(receiver: &str, operation: &str, calls: &mut usize, accepted: bool) {
    let mut verdicts = Vec::new();
    for (element, declaration) in [
        ("string", ""),
        ("A", "type A = \"x\" | \"y\";"),
        ("A", "type A = CEnum<{x:3;y:7}>;"),
    ] {
        let source = format!(
            "{declaration} function f(xs: {}): void {{ {}; }}",
            receiver.replace('E', element),
            operation.replace("E |", &format!("{element} |"))
        );
        let result = check_program(&[SourceFile::new("test.ts", source)]);
        verdicts.push(result.map(|_| ()).map_err(|errors| {
            errors
                .iter()
                .map(|e| {
                    (
                        e.code.as_str().to_string(),
                        e.message.replace('A', "string"),
                    )
                })
                .collect::<Vec<_>>()
        }));
        *calls += 1;
    }
    assert_eq!(
        verdicts[0].is_ok(),
        accepted,
        "acceptance {receiver}: {operation}: {:?}",
        verdicts[0]
    );
    if ["xs.find(", "xs.findLast(", "xs.get("]
        .iter()
        .any(|call| operation.starts_with(call))
    {
        let (member, noun, replacement, alias_replacement, q) = if operation.starts_with("xs.get(")
        {
            (
                "get(key)",
                "value",
                "`has(key)` and `getOr`, or `Map<K, V | undefined>`",
                "`has(key) and getOr`",
                "Q24",
            )
        } else if operation.starts_with("xs.findLast(") {
            (
                "findLast",
                "element",
                "`findLastIndex` or `(T | undefined)[]`",
                "`findLastIndex`",
                "Q22",
            )
        } else {
            (
                "find",
                "element",
                "`findIndex` or `(T | undefined)[]`",
                "`findIndex`",
                "Q22",
            )
        };
        for (index, verdict) in verdicts.iter().enumerate() {
            let (rule, fix) = if index == 0 {
                ("459.1 rule 4", replacement)
            } else {
                ("195.5", alias_replacement)
            };
            let expected = format!("`{member}` is rejected: On a nullable {noun}, the result needs both `null` and `undefined`, and a miss and a stored `null` have one representation (compiler.md §{rule}); use {fix} ({q})");
            assert_eq!(
                verdict,
                &Err(vec![("S014".to_owned(), expected)]),
                "{operation}"
            );
        }
        return;
    }
    assert_eq!(verdicts[0], verdicts[1], "{receiver}: {operation}");
    assert_eq!(verdicts[0], verdicts[2], "wire {receiver}: {operation}");
}
