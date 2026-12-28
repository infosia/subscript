//! §433: nested stores and element copies match the corpus golden.
//! Only interpreter coverage is unique; golden.rs covers JIT and C.
//! Cost: 17 corpus entries take about 0.27 seconds in the interpreter.
//! Interpreter parity: 47 method triples take 0.261 seconds in debug.

#[path = "../../compiler/tests/corpus/nullable_methods.rs"]
mod nullable_methods;

use std::{fs, path::Path, time::Instant};
use subscript_codegen::{interpreter::interpret, lir::lower_module};
use subscript_compiler::{check_program, SourceFile};

#[test]
fn nested_places_in_the_interpreter() {
    let started = Instant::now();
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../corpus/accept");
    let mut count = 0;
    for entry in fs::read_dir(&corpus).expect("corpus") {
        let path = entry.expect("entry").path();
        let name = path.file_stem().unwrap().to_string_lossy();
        let Some(number) = name.get(1..4).and_then(|text| text.parse::<u32>().ok()) else {
            continue;
        };
        if !(581..=597).contains(&number) || path.extension().is_none_or(|ext| ext != "ts") {
            continue;
        }
        count += 1;
        let source = fs::read_to_string(&path).expect("source");
        let expected = fs::read(path.with_extension("expected")).expect("golden");
        let files = [SourceFile::entry("nested.ts", &source)];
        let module = check_program(&files).expect("checks");
        let lir = lower_module(&module).expect("lowers");
        assert_eq!(
            interpret(&lir).expect("interpreter"),
            expected,
            "{name}: interpreter"
        );
    }
    assert_eq!(count, 17, "all new corpus entries must run");
    eprintln!("nested corpus interpreter: {:?}", started.elapsed());
}

/// Each checker method has equal interpreter output for all three element types.
#[test]
fn checker_method_outputs_match_in_the_interpreter() {
    let started = Instant::now();
    use subscript_compiler::hir::{ArrFn, MapFn};
    let mut count = 0;
    let mut arrays = ArrFn::ALL
        .iter()
        .map(|m| m.name())
        .chain(["push", "pop", "toString"])
        .collect::<Vec<_>>();
    let fixed = nullable_methods::prelude_methods("FixedArray");
    let mut maps = MapFn::ALL.iter().map(|m| m.name()).collect::<Vec<_>>();
    nullable_methods::include_prelude_methods(&mut arrays, "Array");
    nullable_methods::include_prelude_methods(&mut maps, "Map");
    nullable_methods::include_prelude_methods(&mut maps, "MapConstructor");
    for (interface, receiver, initializer, methods) in [
        ("Array", "(E | null)[]", "[\"x\", null]", arrays),
        (
            "FixedArray",
            "FixedArray<E | null, 2>",
            "[\"x\", null]",
            fixed,
        ),
        (
            "Map",
            "Map<string, E | null>",
            "new Map<string, E | null>()",
            maps,
        ),
    ] {
        for name in methods {
            let operation = match name {
                "at" => "print(`${xs.at(1) === null}`);",
                "findLast" => "xs.findLast(x => x === null);",
                "findLastIndex" | "findIndex" => "print(`${xs.METHOD(x => x === null)}`);",
                "filter" => "for (const x of xs.filter(x => x === null)) print(`${x === null}`);",
                "some" | "every" => "print(`${xs.METHOD(x => x === null)}`);",
                "forEach" => "xs.forEach(x => print(`${x === null}`));",
                "map" => "for (const x of xs.map(x => x)) print(`${x === null}`);",
                "reduce" | "reduceRight" => {
                    "print(`${xs.METHOD((acc, x) => acc + (x === null ? 1 : 0), 0)}`);"
                }
                "getOr" => "xs.set(\"k\", null); print(`${xs.getOr(\"k\", \"x\") === null}`);",
                "indexOf" | "lastIndexOf" | "includes" | "fill" | "push" | "unshift" => {
                    "xs.METHOD(null);"
                }
                "slice" | "splice" => "xs.METHOD(0);",
                "copyWithin" => "xs.copyWithin(0, 1);",
                "concat" => "xs.concat(xs);",
                "flatMap" => "xs.flatMap(x => [x]);",
                "sort" => "xs.sort((a, b) => 0);",
                "join" | "toString" | "pop" | "shift" | "reverse" | "clear" => "xs.METHOD();",
                "Map" => "new Map<string, E | null>(xs);",
                "size" => "print(`${xs.size}`);",
                "get" | "has" | "delete" => "xs.METHOD(\"k\");",
                "set" => "xs.set(\"k\", null);",
                "groupBy" => "Map.groupBy(Array.of<E | null>(null), x => \"k\");",
                "find" => "xs.find(x => x === null);",
                _ => panic!("no runtime program for {interface}.{name}"),
            }
            .replace("METHOD", name);
            let mut outputs = Vec::new();
            for (element, declaration) in [
                ("string", ""),
                ("A", "type A = \"x\" | \"y\";"),
                ("A", "type A = CEnum<{x:3;y:7}>;"),
            ] {
                let visit = if interface == "Map" {
                    "xs.values()"
                } else {
                    "xs"
                };
                let source = format!("{declaration} export function main(): void {{ const xs: {} = {}; {} for (const item of {visit}) print(`${{item === null}}`); }}", receiver.replace('E', element), initializer.replace('E', element), operation.replace("E |", &format!("{element} |")));
                match check_program(&[SourceFile::entry("method.ts", source)]) {
                    Ok(module) => outputs.push(Some(
                        interpret(&lower_module(&module).expect("lower")).expect("interpreter"),
                    )),
                    Err(_) => outputs.push(None),
                }
            }
            let rejected = match interface {
                "Array" => matches!(name, "find" | "findLast" | "join" | "toString"),
                "FixedArray" => false,
                "Map" => name == "get",
                _ => unreachable!(),
            };
            assert_eq!(
                outputs[0].is_some(),
                !rejected,
                "acceptance {interface}.{name}"
            );
            assert_eq!(outputs[0], outputs[1], "{interface}.{name}");
            assert_eq!(outputs[0], outputs[2], "wire {interface}.{name}");
            count += 1;
        }
    }
    eprintln!(
        "nullable runtime parity: {count} triples in {:?}",
        started.elapsed()
    );
}
