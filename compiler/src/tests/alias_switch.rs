//! Tests Q32 string aliases, wire mappings, and exhaustive switch return flow.
use super::*;

#[test]
fn string_literal_union_members_are_contextually_typed() {
    let module = check_one(
        "type Format = \"a\" | \"b\";\n\
         @ValueType\n\
         class Box {\n\
           value: Format;\n\
           constructor(value: Format) { this.value = value; }\n\
         }\n\
         function pass(value: Format): Format { return value; }\n\
         export function main(): void {\n\
           const value: Format = \"a\";\n\
           const values: Format[] = [\"a\", \"b\"];\n\
           const box: Box = new Box(\"b\");\n\
           print(`${pass(value)}:${values[1]}:${box.value}:${value === \"a\"}`);\n\
         }\n",
    )
    .expect("Q32 member literals check cleanly in every contextual position");
    assert_eq!(module.string_aliases.len(), 1);
    assert_eq!(module.string_aliases[0].members, ["a", "b"]);
    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("main");
    let hir::Stmt::Let { ty, init, .. } = &main.body[0] else {
        panic!("first statement is a binding");
    };
    assert_eq!(*ty, Type::StringAlias(StringAliasId(0)));
    assert_eq!(init.kind, hir::ExprKind::Int(0));
}

#[test]
fn string_literal_union_nonmember_is_rejected() {
    let diagnostics = check_one(
        "type Format = \"a\" | \"b\";\n\
         export function main(): void {\n\
           const value: Format = \"c\";\n\
         }\n",
    )
    .expect_err("non-member literal must be rejected");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert_eq!(diagnostics[0].pos.line, 3);
}

#[test]
fn same_membered_string_literal_unions_are_nominal() {
    let diagnostics = check_one(
        "type Left = \"a\" | \"b\";\n\
         type Right = \"a\" | \"b\";\n\
         export function main(): void {\n\
           const left: Left = \"a\";\n\
           const right: Right = left;\n\
         }\n",
    )
    .expect_err("same-membered aliases must remain distinct");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert_eq!(diagnostics[0].pos.line, 5);
}

#[test]
fn string_literal_union_is_rejected_in_a_boundary_signature() {
    let diagnostics = check_program(&[
        SourceFile::ambient(
            "boundary.d.ts",
            "type Format = \"a\" | \"b\";\n\
             declare class Boundary {\n\
               value: Format;\n\
               constructor(value: Format);\n\
             }\n",
        ),
        SourceFile::new(
            "test.ts",
            "export function main(): void { print(\"ok\"); }\n",
        ),
    ])
    .expect_err("Q32 aliases are not boundary types");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(
        diagnostics[0]
            .message
            .contains("cannot appear in a boundary signature"),
        "{}",
        diagnostics[0].message
    );

    let diagnostics = check_one(
        "type Format = \"a\" | \"b\";\n\
         export function boundary(value: Format): void { print(`${value}`); }\n\
         export function main(): void { print(\"ok\"); }\n",
    )
    .expect_err("Q32 aliases are not exported boundary types");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(
        diagnostics[0].message.contains("boundary signature"),
        "{}",
        diagnostics[0].message
    );
}

#[test]
fn wire_mapped_alias_is_accepted_at_foreign_parameter_and_return_positions() {
    let module = check_program(&[
        SourceFile::ambient(
            "wire.d.ts",
            "// @subscript-c-header include=\"wire.h\"\n\
             type WireMode = CEnum<{ \"m0\": 0x10; \"m1\": 23; \"m2\": -7 }>;\n\
             declare function takeWire(value: WireMode): i32;\n\
             declare function returnWire(): WireMode;\n",
        ),
        SourceFile::new(
            "test.ts",
            "export function main(): void {\n\
               const value: WireMode = returnWire();\n\
               print(`${takeWire(value)}:${value}`);\n\
             }\n",
        ),
    ])
    .expect("R23 aliases are direct foreign boundary scalars");
    assert_eq!(module.string_aliases[0].members, ["m0", "m1", "m2"]);
    assert_eq!(
        module.string_aliases[0].wire_values.as_deref(),
        Some(&[16, 23, -7][..])
    );
    assert!(matches!(
        module.foreign_fns[0].params[0].ty,
        Type::StringAlias(StringAliasId(0))
    ));
    assert!(matches!(
        module.foreign_fns[1].ret,
        Type::StringAlias(StringAliasId(0))
    ));
}

#[test]
fn wire_mapped_alias_is_accepted_in_boundary_struct_pair_and_constructor_positions() {
    let module = check_program(&[
        SourceFile::ambient(
            "wire.d.ts",
            "// @subscript-c-header include=\"wire.h\"\n\
             // @subscript-c-descriptor function=\"takeModes\" parameter=\"modes\" aggregate=\"WireModes\" element=\"WireModeC\" const=true\n\
             type WireMode = CEnum<{ \"m0\": 0x10; \"m1\": 23; \"m2\": -7 }>;\n\
             declare class WireRecord {\n\
               mode: WireMode;\n\
               modes: WireMode[];\n\
               constructor(mode: WireMode, modes: WireMode[]);\n\
             }\n\
             declare function takeModes(modes: WireMode[]): i32;\n",
        ),
        SourceFile::new(
            "test.ts",
            "export function main(): void {\n\
               const record: WireRecord = new WireRecord(\"m2\", [\"m0\", \"m1\"]);\n\
               print(`${record.mode}:${takeModes(record.modes)}`);\n\
             }\n",
        ),
    ])
    .expect("§52 wire aliases are legal in all three new boundary positions");
    let record = module
        .classes
        .iter()
        .find(|class| class.name == "WireRecord")
        .expect("WireRecord boundary class");
    assert!(matches!(record.fields[0].ty, Type::StringAlias(_)));
    assert!(matches!(
        record.fields[1].ty,
        Type::Array(ref element) if matches!(&**element, Type::StringAlias(_))
    ));
    assert!(matches!(
        module.foreign_fns[0].params[0].ty,
        Type::Array(ref element) if matches!(&**element, Type::StringAlias(_))
    ));
}

#[test]
fn plain_string_alias_stays_rejected_in_each_new_boundary_position() {
    for (label, declaration) in [
        (
            "struct member",
            "declare class Boundary { value: PlainMode; constructor(value: i32); }\n",
        ),
        (
            "pair element",
            "declare class Boundary { values: PlainMode[]; constructor(values: i32[]); }\n",
        ),
        (
            "constructor parameter",
            "declare class Boundary { value: i32; constructor(value: PlainMode); }\n",
        ),
    ] {
        let mirror = format!(
            "// @subscript-c-header include=\"plain.h\"\n\
             type PlainMode = \"m0\" | \"m1\";\n{declaration}"
        );
        let diagnostics = check_program(&[
            SourceFile::ambient("plain.d.ts", mirror),
            SourceFile::new("test.ts", "export function main(): void {}\n"),
        ])
        .unwrap_err();
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("cannot appear in a boundary signature")),
            "plain alias {label} unexpectedly lacked the boundary rejection: {diagnostics:?}"
        );
    }
}

#[test]
fn wire_alias_absence_sentinel_is_outside_the_wire_set() {
    let module = check_one(
        "type Mode = CEnum<{ \"min\": -2147483648; \"next\": -2147483647 }>;\n\
         @Descriptor\n\
         class Options { mode?: Mode; }\n\
         export function main(): void { const options: Options = {}; }\n",
    )
    .expect("wire alias may use values that collide with the plain sentinel policy");
    assert_eq!(module.string_aliases[0].absence_discriminant(), -2147483646);
}

#[test]
fn enum_member_accepts_nested_negation() {
    let module =
        check_one("enum E { A = -(-5) }\nexport function main(): void { print(`${E.A}`); }\n")
            .expect("nested enum negation checks");
    assert_eq!(module.enums[0].members, vec![("A".to_string(), 5)]);
}

#[test]
fn plain_string_alias_stays_rejected_at_foreign_parameter_and_return_positions() {
    let diagnostics = check_program(&[
        SourceFile::ambient(
            "plain.d.ts",
            "// @subscript-c-header include=\"plain.h\"\n\
             type PlainMode = \"m0\" | \"m1\";\n\
             declare function takePlain(value: PlainMode): PlainMode;\n",
        ),
        SourceFile::new("test.ts", "export function main(): void {}\n"),
    ])
    .expect_err("plain Q32 aliases remain barred from foreign signatures");
    assert!(diagnostics.iter().any(|diagnostic| diagnostic
        .message
        .contains("cannot appear in a boundary signature")));
}

#[test]
fn wire_mapped_alias_rejects_fractional_duplicate_out_of_range_and_empty_mappings() {
    for (source, message) in [
        (
            "type Bad = CEnum<{ \"m0\": 1.5 }>;\n",
            "must be an integer literal",
        ),
        (
            "type Bad = CEnum<{ \"m0\": 7; \"m1\": 7 }>;\n",
            "duplicate CEnum wire value 7",
        ),
        (
            "type Bad = CEnum<{ \"m0\": 2147483648 }>;\n",
            "outside the i32 range",
        ),
        ("type Bad = CEnum<{}>;\n", "must have at least one member"),
    ] {
        let diagnostics = check_one(source).expect_err("invalid CEnum mapping must fail");
        assert!(
            diagnostics[0].message.contains(message),
            "{}",
            diagnostics[0].message
        );
    }
}

#[test]
fn exhaustive_string_literal_union_switch_is_accepted() {
    let module = check_one(
        "type Format = \"a\" | \"b\" | \"c\";\n\
         function classify(value: Format): void {\n\
           switch (value) {\n\
             case \"a\": break;\n\
             case \"b\": break;\n\
             case \"c\": break;\n\
           }\n\
         }\n\
         export function main(): void { classify(\"a\"); }\n",
    )
    .expect("an exhaustive Q32 switch checks cleanly");
    let classify = module
        .functions
        .iter()
        .find(|function| function.name == "classify")
        .expect("classify function");
    let hir::Stmt::Switch {
        cases,
        disc: _,
        pos: _,
    } = &classify.body[0]
    else {
        panic!("classify body begins with a switch");
    };
    let discriminants = cases
        .iter()
        .map(|case| case.test.as_ref().map(|test| &test.kind))
        .collect::<Vec<_>>();
    assert_eq!(
        discriminants,
        [
            Some(&hir::ExprKind::Int(0)),
            Some(&hir::ExprKind::Int(1)),
            Some(&hir::ExprKind::Int(2)),
        ]
    );
}

#[test]
fn string_literal_union_switch_default_accepts_a_subset() {
    check_one(
        "type Format = \"a\" | \"b\" | \"c\";\n\
         function classify(value: Format): void {\n\
           switch (value) {\n\
             case \"b\": break;\n\
             default: break;\n\
           }\n\
         }\n\
         export function main(): void { classify(\"a\"); }\n",
    )
    .expect("a default permits a distinct subset of Q32 members");
}

#[test]
fn string_literal_union_switch_missing_member_is_rejected() {
    let diagnostics = check_one(
        "type Format = \"a\" | \"b\" | \"c\";\n\
         function classify(value: Format): void {\n\
           switch (value) {\n\
             case \"a\": break;\n\
             case \"c\": break;\n\
           }\n\
         }\n",
    )
    .expect_err("a default-free Q32 switch must be exhaustive");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(diagnostics[0].message.contains("`Format`"));
    assert!(diagnostics[0].message.contains("\"b\""));
}

#[test]
fn string_literal_union_switch_duplicate_member_is_rejected() {
    let diagnostics = check_one(
        "type Format = \"a\" | \"b\";\n\
         function classify(value: Format): void {\n\
           switch (value) {\n\
             case \"a\": break;\n\
             case \"a\": break;\n\
             case \"b\": break;\n\
           }\n\
         }\n",
    )
    .expect_err("a Q32 switch member may appear only once");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(diagnostics[0]
        .message
        .contains("duplicate case label \"a\""));
    assert!(diagnostics[0].message.contains("`Format`"));
}

#[test]
fn string_literal_union_switch_nonmember_is_rejected() {
    let diagnostics = check_one(
        "type Format = \"a\" | \"b\";\n\
         function classify(value: Format): void {\n\
           switch (value) {\n\
             case \"a\": break;\n\
             case \"other\": break;\n\
             default: break;\n\
           }\n\
         }\n",
    )
    .expect_err("a Q32 switch label must name a member");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(diagnostics[0].message.contains("\"other\""));
    assert!(diagnostics[0].message.contains("`Format`"));
}

#[test]
fn exhaustive_string_literal_union_switch_satisfies_return_flow() {
    check_one(
        "type GPUBufferMapState = \"unmapped\" | \"pending\" | \"mapped\";\n\
         function lower(v: GPUBufferMapState): i32 {\n\
           switch (v) {\n\
             case \"unmapped\": return 1;\n\
             case \"pending\": return 2;\n\
             case \"mapped\": return 3;\n\
           }\n\
         }\n\
         export function main(): void { print(`${lower(\"mapped\")}`); }\n",
    )
    .expect("all diverging arms make an exhaustive Q32 switch diverge");
}

#[test]
fn exhaustive_string_literal_union_switch_with_break_fails_return_flow() {
    let diagnostics = check_one(
        "type Mode = \"a\" | \"b\";\n\
         function classify(value: Mode): i32 {\n\
           switch (value) {\n\
             case \"a\": return 1;\n\
             case \"b\": break;\n\
           }\n\
         }\n",
    )
    .expect_err("a breaking Q32 arm still falls through the switch");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(diagnostics[0].message.contains("not all paths return"));
}

#[test]
fn default_bearing_switch_return_flow_is_unchanged() {
    check_one(
        "function classify(value: string): i32 {\n\
           switch (value) {\n\
             case \"a\": return 1;\n\
             default: return 2;\n\
           }\n\
         }\n\
         export function main(): void { print(`${classify(\"a\")}`); }\n",
    )
    .expect("a default-bearing all-return switch retains existing flow behavior");
}

#[test]
fn defaultless_non_alias_switches_do_not_satisfy_return_flow() {
    for source in [
        "function classify(value: i32): i32 { switch (value) { case 0: return 1; } }\n",
        "function classify(value: string): i32 { switch (value) { case \"a\": return 1; } }\n",
        "enum Mode { A, B }\nfunction classify(value: Mode): i32 { switch (value) { case Mode.A: return 1; } }\n",
        "enum Mode { A, B }\nfunction classify(value: Mode): i32 { switch (value) { case Mode.A: return 1; case Mode.B: break; } }\n",
        "enum Mode { A, B }\nfunction classify(value: Mode): i32 { switch (value) { case Mode.A: return 1; case Mode.B: print(\"b\"); } }\n",
    ] {
        let diagnostics = check_one(source)
            .expect_err("default-less non-alias switches retain conservative return flow");
        assert_eq!(diagnostics[0].code, RuleCode::S100);
        assert!(diagnostics[0].message.contains("not all paths return"));
    }
}

/// The switch statements of one function body, in source order, outside
/// lambda bodies.
fn function_switches(module: &crate::hir::Module, name: &str) -> Vec<crate::hir::Stmt> {
    fn collect(statements: &[crate::hir::Stmt], out: &mut Vec<crate::hir::Stmt>) {
        for statement in statements {
            match statement {
                crate::hir::Stmt::Switch { cases, .. } => {
                    out.push(statement.clone());
                    for case in cases {
                        collect(&case.body, out);
                    }
                }
                crate::hir::Stmt::Block(body) => collect(body, out),
                _ => {}
            }
        }
    }
    let function = module
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("function `{name}`"));
    let mut out = Vec::new();
    collect(&function.body, &mut out);
    out
}

/// The switch that is the last statement of the `then` branch of the
/// last statement of a function body.
fn function_switches_in_if(module: &crate::hir::Module, name: &str) -> crate::hir::Stmt {
    let function = module
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("function `{name}`"));
    let Some(crate::hir::Stmt::If { then, .. }) = function.body.last() else {
        panic!("`{name}` ends with an if statement");
    };
    let mut statement = then.last().expect("then branch statement");
    while let crate::hir::Stmt::Block(body) = statement {
        statement = body.last().expect("block statement");
    }
    statement.clone()
}

/// The test of each arm of a switch, with `None` for `default`.
fn switch_arm_tests(statement: &crate::hir::Stmt) -> Vec<Option<i64>> {
    let crate::hir::Stmt::Switch { cases, .. } = statement else {
        panic!("switch statement");
    };
    cases
        .iter()
        .map(|case| {
            case.test.as_ref().map(|test| match test.kind {
                crate::hir::ExprKind::EnumMember { value, .. } => value,
                _ => panic!("enum member case test"),
            })
        })
        .collect()
}

#[test]
fn exhaustive_enum_switch_ends_the_return_flow_with_a_trap_arm() {
    let module = check_one(
        "enum Shape { Circle, Square = 4 }\n\
         function sides(s: Shape): i32 {\n\
           switch (s) {\n\
             case Shape.Circle: return 0;\n\
             case Shape.Square: return 4;\n\
           }\n\
         }\n\
         function grouped(s: Shape): i32 {\n\
           switch (s) {\n\
             case Shape.Circle:\n\
             case Shape.Square:\n\
               switch (s) { case Shape.Circle: return 1; case Shape.Square: return 2; }\n\
           }\n\
         }\n\
         export function main(): void {\n\
           const f = (s: Shape): i32 => { switch (s) { case Shape.Circle: return 0; case Shape.Square: return 4; } };\n\
           print(`${sides(Shape.Square)} ${grouped(Shape.Circle)} ${f(Shape.Circle)}`);\n\
         }\n",
    )
    .expect("a value function with a case for each enum member needs no return after the switch");
    let switches = function_switches(&module, "sides");
    assert_eq!(switches.len(), 1);
    assert_eq!(switch_arm_tests(&switches[0]), [Some(0), Some(4), None]);
    let crate::hir::Stmt::Switch { cases, pos, .. } = &switches[0] else {
        panic!("switch statement");
    };
    assert_eq!((pos.line, pos.col), (3, 1));
    let [crate::hir::Stmt::Expr(trap)] = cases[2].body.as_slice() else {
        panic!("one trap statement in the added arm");
    };
    assert!(matches!(
        &trap.kind,
        crate::hir::ExprKind::Call {
            callee: crate::hir::Callee::Ambient(crate::hir::AmbientFn::Unreachable),
            args,
         .. } if args.is_empty()
    ));
    assert_eq!(&trap.pos, pos);
    assert_eq!(&cases[2].pos, pos);
    let nested = function_switches(&module, "grouped");
    assert_eq!(nested.len(), 2);
    for statement in &nested {
        assert_eq!(switch_arm_tests(statement).last(), Some(&None));
    }
}

#[test]
fn enum_switch_trap_arm_needs_a_value_function_and_no_default() {
    let module = check_one(
        "enum Shape { Circle, Square }\n\
         function effect(s: Shape): void {\n\
           switch (s) {\n\
             case Shape.Circle: return;\n\
             case Shape.Square: return;\n\
           }\n\
         }\n\
         function fallback(s: Shape): i32 {\n\
           switch (s) {\n\
             case Shape.Circle: return 0;\n\
             case Shape.Square: return 4;\n\
             default: return 9;\n\
           }\n\
         }\n\
         function partial(s: Shape): i32 {\n\
           switch (s) {\n\
             case Shape.Circle: return 0;\n\
             case Shape.Square: break;\n\
           }\n\
           return 4;\n\
         }\n\
         export function main(): void {\n\
           effect(Shape.Circle);\n\
           print(`${fallback(Shape.Square)} ${partial(Shape.Square)}`);\n\
         }\n",
    )
    .expect("each switch keeps its arms");
    let effect = function_switches(&module, "effect");
    assert_eq!(switch_arm_tests(&effect[0]), [Some(0), Some(1)]);
    let fallback = function_switches(&module, "fallback");
    assert_eq!(switch_arm_tests(&fallback[0]), [Some(0), Some(1), None]);
    let partial = function_switches(&module, "partial");
    assert_eq!(switch_arm_tests(&partial[0]), [Some(0), Some(1)]);
    let module = check_one(
        "enum Shape { Circle, Square }\n\
         function later(s: Shape): i32 {\n\
           switch (s) {\n\
             case Shape.Circle: return 1;\n\
             case Shape.Square: return 2;\n\
           }\n\
           return 3;\n\
         }\n\
         function branch(s: Shape, flag: boolean): i32 {\n\
           if (flag) {\n\
             switch (s) {\n\
               case Shape.Circle: return 1;\n\
               case Shape.Square: return 2;\n\
             }\n\
           } else {\n\
             return 0;\n\
           }\n\
         }\n\
         export function main(): void { print(`${later(Shape.Circle)} ${branch(Shape.Square, true)}`); }\n",
    )
    .expect("a tail switch in an if-branch ends the return flow");
    // §200.1 rule 2a: a statement after the switch keeps the switch unchanged.
    let later = function_switches(&module, "later");
    assert_eq!(switch_arm_tests(&later[0]), [Some(0), Some(1)]);
    let branch = function_switches_in_if(&module, "branch");
    assert_eq!(switch_arm_tests(&branch), [Some(0), Some(1), None]);
    let diagnostics = check_one(
        "enum Shape { Circle, Square, Triangle }\n\
         function sides(s: Shape): i32 {\n\
           switch (s) {\n\
             case Shape.Circle: return 0;\n\
             case Shape.Square: return 4;\n\
           }\n\
         }\n",
    )
    .expect_err("a switch with one member missing keeps the return-flow rejection");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(diagnostics[0].message.contains("not all paths return"));
}

#[test]
fn exhaustive_alias_switch_divergence_is_recursive() {
    check_one(
        "type Outer = \"a\" | \"b\";\n\
         type Inner = \"x\" | \"y\";\n\
         function classify(outer: Outer, inner: Inner): i32 {\n\
           switch (outer) {\n\
             case \"a\": return 1;\n\
             case \"b\":\n\
               switch (inner) {\n\
                 case \"x\": return 2;\n\
                 case \"y\": unreachable();\n\
               }\n\
           }\n\
         }\n\
         export function main(): void { print(`${classify(\"b\", \"x\")}`); }\n",
    )
    .expect("nested exhaustive Q32 switches compose divergence");
}

#[test]
fn unreachable_call_statement_satisfies_function_return_flow() {
    check_one(
        "function nonnegative(value: i32): i32 {\n\
           if (value >= 0) { return value; }\n\
           unreachable();\n\
         }\n\
         export function main(): void { print(`${nonnegative(4)}`); }\n",
    )
    .expect("an unreachable() tail diverges");
}

#[test]
fn exhaustive_alias_switch_satisfies_lambda_return_flow() {
    check_one(
        "type Mode = \"a\" | \"b\";\n\
         export function main(): void {\n\
           const classify: (value: Mode) => i32 = (value: Mode): i32 => {\n\
             switch (value) {\n\
               case \"a\": return 1;\n\
               case \"b\": return 2;\n\
             }\n\
           };\n\
           print(`${classify(\"a\")}`);\n\
         }\n",
    )
    .expect("the lambda return-flow site shares exhaustive Q32 divergence");
}
