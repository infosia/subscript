//! Representation verification (compiler.md §407 rules 9 and 10, §407.3 item 5).
//! Cost: seven checker runs and six lowerings of small programs, three
//! interpreter runs, and three JIT runs; no C compiler and no subprocess.
//! Measured: 0.08 s (debug, five tests).

use super::*;

fn module() -> Module {
    let hir = check_program(&[SourceFile::entry(
        "alias.ts",
        r#"
        type A = "a" | "b";
        class Holder { value: A = "a"; }
        export function main(): void {
            let value: A = "a";
            print(`${value}`);
            const holder = new Holder();
            print(`${holder.value}`);
        }
    "#,
    )])
    .expect("alias control checks");
    lower_module(&hir).expect("alias control lowers")
}

#[test]
fn verifier_rejects_nullable_alias_in_local_field_and_nested_type() {
    let mut control = module();
    let alias = Type::StringAlias(subscript_compiler::StringAliasId(0));
    let function = &mut control.functions[0];
    function.locals.push(lir::Local {
        id: lir::LocalId(function.locals.len() as u32),
        source_name: "alias_storage".into(),
        ty: ValueType::Data(alias.clone()),
        mutable: true,
        storage: lir::LocalStorageClass::Activation,
        pos: function.pos.clone(),
    });
    verify_module(&control).expect("non-nullable control verifies");
    for position in 0..3 {
        let mut invalid = control.clone();
        let nullable = Type::nullable(alias.clone());
        match position {
            0 => {
                let local = invalid
                    .functions
                    .iter_mut()
                    .flat_map(|function| &mut function.locals)
                    .find(|local| local.ty == ValueType::Data(alias.clone()))
                    .expect("alias local");
                local.ty = ValueType::Data(nullable);
            }
            1 => invalid.classes[0].fields[0].ty = nullable,
            _ => invalid.classes[0].fields[0].ty = Type::array(nullable),
        }
        let errors = verify_module(&invalid).expect_err("nullable alias must fail");
        assert!(
            errors.iter().any(|error| error
                .message
                .contains("LIR holds Nullable of a string-literal alias")),
            "{errors:?}"
        );
    }
}

/// The integer comparisons of `function_name` with an alias constant.
fn alias_comparisons(module: &Module, function_name: &str) -> Vec<(lir::BinaryOp, i64)> {
    let function = module
        .functions
        .iter()
        .find(|function| function.source_name == function_name)
        .unwrap_or_else(|| panic!("function {function_name}"));
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| {
            let InstructionKind::Binary(op) = &instruction.kind else {
                return None;
            };
            instruction
                .operands
                .iter()
                .find_map(|operand| match operand {
                    Operand::Constant(lir::Constant {
                        ty: Type::StringAlias(_),
                        kind: lir::ConstantKind::Integer(value),
                    }) => Some((*op, *value)),
                    _ => None,
                })
        })
        .collect()
}

#[test]
fn a_null_test_is_an_integer_comparison_with_the_reserved_discriminant() {
    let hir = check_program(&[SourceFile::entry(
        "alias.ts",
        r#"
        type A = "a" | "b";
        type W = CEnum<{ low: 3; high: 0; }>;
        function plain(value: A | null): boolean { return value === null; }
        function wire(value: W | null): boolean { return null !== value; }
        function member(value: A | null): boolean { return value === "b"; }
        export function main(): void {
            print(`${plain(null)} ${wire("high")} ${member("b")}`);
        }
    "#,
    )])
    .expect("nullable alias program checks");
    let module = lower_module(&hir).expect("nullable alias program lowers");
    verify_module(&module).expect("nullable alias program verifies");
    let text = print_module(&module);
    assert!(!text.contains("Nullable"), "{text}");
    assert_eq!(
        alias_comparisons(&module, "plain"),
        vec![(lir::BinaryOp::Eq, -1)],
        "{text}"
    );
    assert_eq!(
        alias_comparisons(&module, "wire"),
        vec![(lir::BinaryOp::Ne, i64::from(i32::MIN))],
        "{text}"
    );
    // Control: a member comparison compares with the member discriminant.
    assert_eq!(
        alias_comparisons(&module, "member"),
        vec![(lir::BinaryOp::Eq, 1)],
        "{text}"
    );
}

/// The places of a `null` that the mapping of §407 rule 10 does not list
/// by name: a lambda call argument, a lambda parameter default, a `?:`
/// nested in an argument, a getter `return`, and a parameter property
/// default. Each lowers, verifies, and runs with the value of the
/// source in the interpreter and in the JIT.
#[test]
fn a_null_in_each_unlisted_place_runs_with_its_value() {
    let source = r#"
        type A = "a" | "b";
        function key(x: A | null): string { return x === null ? "none" : `${x}`; }
        class Holder {
            constructor(readonly held: A | null = null) {}
            get current(): A | null { return null; }
        }
        function nested(flag: boolean): string { return key(flag ? (flag ? null : "b") : "a"); }
        export function main(): void {
            const g = (x: A | null): string => key(x);
            print(g(null));
            const h = (x: A | null = null): string => key(x);
            print(h());
            print(h("a"));
            const walk = (n: i32, x: A | null = null): string =>
                n <= 0 ? key(x) : walk(n - 1, n === 2 ? "b" : null);
            print(walk(1));
            print(walk(0, "b"));
            print(nested(true));
            print(nested(false));
            const holder = new Holder();
            print(key(holder.held));
            print(key(holder.current));
            print(key(new Holder("b").held));
        }
    "#;
    let sources = [SourceFile::entry("alias.ts", source)];
    let hir = check_program(&sources).expect("unlisted places check");
    let module = lower_module(&hir).expect("unlisted places lower");
    verify_module(&module).expect("unlisted places verify");
    let expected = "none\nnone\na\nnone\nb\nnone\na\nnone\nnone\nb\n";
    let interpreted = interpret(&module).expect("unlisted places interpret");
    assert_eq!(String::from_utf8_lossy(&interpreted), expected);
    let jit = run_jit(&sources).expect("unlisted places run in the JIT");
    assert_eq!(String::from_utf8_lossy(&jit), expected);
}

/// A `null` under `as A | null` is the reserved discriminant in each
/// tier: a local that a lambda does not write, and an argument.
#[test]
fn a_null_under_an_assertion_runs_as_the_reserved_discriminant() {
    for source in [
        r#"
        type D = "a" | "b";
        export function main(): void {
            let x = null as D | null;
            const set = (flag: boolean): void => { if (flag) { x = "b"; } };
            set(false);
            if (x !== null) { print(`${x}`); } else { print("none"); }
        }
    "#,
        r#"
        type D = "a" | "b";
        function key(x: D | null): string { return x === null ? "none" : `${x}`; }
        export function main(): void { print(key(null as D | null)); }
    "#,
    ] {
        let sources = [SourceFile::entry("alias.ts", source)];
        let hir = check_program(&sources).expect("assertion form checks");
        let module = lower_module(&hir).expect("assertion form lowers");
        verify_module(&module).expect("assertion form verifies");
        let interpreted = interpret(&module).expect("assertion form interprets");
        assert_eq!(String::from_utf8_lossy(&interpreted), "none\n", "{source}");
        let jit = run_jit(&sources).expect("assertion form runs in the JIT");
        assert_eq!(String::from_utf8_lossy(&jit), "none\n", "{source}");
    }
}

/// The verifier rejects a null that reaches an alias value in the LIR: a
/// null constant of the alias type, and a conversion of a null to the
/// alias (§407 rule 10). The control is the lowered module.
#[test]
fn verifier_rejects_a_null_that_reaches_an_alias_value() {
    let hir = check_program(&[SourceFile::entry(
        "alias.ts",
        r#"
        type A = "a" | "b";
        function key(x: A | null): string { return x === null ? "none" : `${x}`; }
        export function main(): void { print(key(null)); }
    "#,
    )])
    .expect("null argument checks");
    let control = lower_module(&hir).expect("null argument lowers");
    verify_module(&control).expect("null argument verifies");
    let alias = Type::StringAlias(subscript_compiler::StringAliasId(0));
    let reserved = |operand: &Operand| {
        matches!(
            operand,
            Operand::Constant(lir::Constant {
                ty: Type::StringAlias(_),
                kind: lir::ConstantKind::Integer(-1),
            })
        )
    };
    let site = |module: &Module| {
        module
            .functions
            .iter()
            .enumerate()
            .find_map(|(function, declared)| {
                declared
                    .blocks
                    .iter()
                    .enumerate()
                    .find_map(|(block, body)| {
                        body.instructions
                            .iter()
                            .enumerate()
                            .find_map(|(instruction, value)| {
                                value
                                    .operands
                                    .iter()
                                    .position(reserved)
                                    .map(|operand| (function, block, instruction, operand))
                            })
                    })
            })
            .expect("the reserved discriminant argument")
    };
    let (function, block, instruction, operand) = site(&control);

    let mut constant = control.clone();
    constant.functions[function].blocks[block].instructions[instruction].operands[operand] =
        Operand::Constant(lir::Constant {
            ty: alias.clone(),
            kind: lir::ConstantKind::Null,
        });
    let errors = verify_module(&constant).expect_err("a null constant of an alias must fail");
    assert!(
        errors.iter().any(|error| error
            .message
            .contains("a null constant of a string-literal alias")),
        "{errors:?}"
    );

    let mut conversion = control.clone();
    let declared = &mut conversion.functions[function];
    let value = lir::ValueId(declared.values.len() as u32);
    let mut definition = declared.values[0].clone();
    definition.id = value;
    definition.ty = ValueType::Data(alias.clone());
    definition.fresh_owner = false;
    definition.source_name = None;
    declared.values.push(definition);
    let body = &mut declared.blocks[block];
    let mut cast = body.instructions[instruction].clone();
    cast.result = Some(value);
    cast.kind = InstructionKind::Cast;
    cast.count_action = None;
    cast.operands = vec![Operand::Constant(lir::Constant {
        ty: Type::Null,
        kind: lir::ConstantKind::Null,
    })];
    cast.invalidates = Vec::new();
    cast.traps = Vec::new();
    body.instructions[instruction].operands[operand] = Operand::Value(value);
    body.instructions.insert(instruction, cast);
    let errors = verify_module(&conversion).expect_err("a null conversion to an alias must fail");
    assert!(
        errors.iter().any(|error| error
            .message
            .contains("LIR converts a null to a string-literal alias")),
        "{errors:?}"
    );
}

/// Rejects an alias discriminant used as a pointer (§431 rule 4).
#[test]
fn alias_discriminant_cannot_be_cast_to_pointer() {
    let mut invalid = module();
    let function = &mut invalid.functions[0];
    let result = lir::ValueId(function.values.len() as u32);
    let mut definition = function.values[0].clone();
    definition.id = result;
    definition.ty = ValueType::Data(Type::nullable(Type::Str));
    definition.fresh_owner = false;
    definition.source_name = None;
    function.values.push(definition);
    let mut cast = function.blocks[0].instructions[0].clone();
    cast.kind = InstructionKind::Cast;
    cast.result = Some(result);
    cast.operands = vec![Operand::Constant(lir::Constant {
        ty: Type::StringAlias(subscript_compiler::StringAliasId(0)),
        kind: lir::ConstantKind::Integer(-1),
    })];
    cast.count_action = None;
    cast.invalidates.clear();
    cast.traps.clear();
    function.blocks[0].instructions.insert(0, cast);
    let errors = verify_module(&invalid).expect_err("alias pointer cast");
    assert!(
        errors.iter().any(|error| error
            .message
            .contains("alias discriminant cast to a pointer")),
        "{errors:?}"
    );
}

#[test]
fn verifier_rejects_pointer_null_spread_into_discriminants() {
    let hir = check_program(&[SourceFile::entry(
        "spread.ts",
        r#"
        type A = CEnum<{x:3;y:7}>;
        export function main(): void {
            const target: (A | null)[] = ["y", null];
            print(`${target.length}`);
            const n = [null, null];
            const xs = [...n];
            print(`${xs.length}`);
        }
    "#,
    )])
    .expect("control checks");
    let mut module = lower_module(&hir).expect("control lowers");
    verify_module(&module).expect("control verifies");
    let erased = module
        .functions
        .iter()
        .flat_map(|f| &f.values)
        .find_map(|value| match &value.ty {
            ValueType::Data(Type::Array(element))
                if matches!(element.as_ref(), Type::StringAlias(_)) =>
            {
                Some(value.ty.clone())
            }
            _ => None,
        })
        .expect("nullable alias array keeps its alias discriminant type");
    let mut changed = false;
    for function in &mut module.functions {
        for block in &mut function.blocks {
            for instruction in &block.instructions {
                if matches!(instruction.kind, InstructionKind::ArraySpreadLiteral(_)) {
                    let result = instruction.result.expect("spread result");
                    // §407 rule 10 erases the nullable wrapper and keeps the alias discriminant.
                    function.values[result.0 as usize].ty = erased.clone();
                    changed = true;
                }
            }
        }
    }
    assert!(changed);
    let errors = verify_module(&module).expect_err("element representations differ");
    assert!(
        errors.iter().any(|e| e
            .message
            .contains("spread-array literal signature is invalid: element representations differ")),
        "{errors:?}"
    );
}
