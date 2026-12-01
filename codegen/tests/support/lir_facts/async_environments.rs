//! Owned capture layouts follow the independent HIR capture list (§181, §186 rule 4).
use subscript_compiler::{hir, lir as l, Type};

pub(super) fn compare(hir: &hir::Module, lir: &l::Module, findings: &mut Vec<String>) -> usize {
    compare_with_key(hir, lir, findings, true)
}

pub(crate) fn compare_with_key(
    hir: &hir::Module,
    lir: &l::Module,
    findings: &mut Vec<String>,
    instance_key: bool,
) -> usize {
    let mut environments = Vec::new();
    let mut identities = std::collections::HashSet::new();
    super::walk_module_expressions(hir, &mut |expr| {
        if let hir::ExprKind::Lambda {
            id,
            group,
            owns_environment: true,
            captures,
            ..
        } = &expr.kind
        {
            if !captures.is_empty() {
                // §293 rule 4: HIR group identities determine the number of owned environments.
                identities.insert((owner_key(&owner_instance(hir, expr)), group.unwrap_or(*id)));
                environments.push((expr, owner_instance(hir, expr)));
            }
        }
    });
    // compiler.md §371 rule 5a: a lambda in an omitted lambda default is
    // lowered in the default helper of that default.
    for default in super::defaults::omitted_lambda_defaults(hir) {
        let pos = &default.pos;
        let owner = Owner::Default(format!("<default {}:{}:{}>", pos.file, pos.line, pos.col));
        super::walk_expr(hir, default, &mut |expr| {
            if let hir::ExprKind::Lambda {
                id,
                group,
                owns_environment: true,
                captures,
                ..
            } = &expr.kind
            {
                if !captures.is_empty() {
                    identities.insert((owner_key(&owner), group.unwrap_or(*id)));
                    environments.push((expr, owner.clone()));
                }
            }
        });
    }
    let mut matched = std::collections::HashSet::new();
    for (expr, owner) in &environments {
        let hir::ExprKind::Lambda { captures, .. } = &expr.kind else {
            continue;
        };
        // §305 rule 3: a spread map and its adapter share a source position.
        // Match the capture layout before checking the parameter, so a
        // different owned lambda cannot hide a missing parameter. The
        // environment value remains identifiable even if its parameter is lost.
        let function = lir.functions.iter().find(|function| {
            function.kind == l::FunctionKind::Lambda
                && function.pos == expr.pos
                && !matched.contains(&function.id)
                && function.values.first().is_some_and(|value| {
                    let l::ValueType::Data(Type::Class(class)) = value.ty else {
                        return false;
                    };
                    class.0 >= hir.classes.len()
                        && lir.classes.get(class.0).is_some_and(|class| {
                            !class.is_value
                                && class.fields.len() == captures.len()
                                && class.fields.iter().zip(captures).all(|(field, capture)| {
                                    field.ty == capture.ty && field.source_name == capture.name
                                })
                        })
                })
                && (!instance_key || belongs_to(lir, owner.clone(), function.id))
        });
        if let Some(function) = function {
            matched.insert(function.id);
        }
        let actual = function
            .and_then(|function| {
                function
                    .parameters
                    .first()
                    .filter(|parameter| parameter.kind == l::ParameterKind::OwnedEnvironment)
                    .and_then(|parameter| function.values.get(parameter.value.0 as usize))
            })
            .and_then(|value| match value.ty {
                l::ValueType::Data(Type::Class(class)) if class.0 >= hir.classes.len() => {
                    lir.classes.get(class.0)
                }
                _ => None,
            });
        if !actual.is_some_and(|class| {
            !class.is_value
                && class.fields.len() == captures.len()
                && class.fields.iter().zip(captures).all(|(field, capture)| {
                    field.ty == capture.ty && field.source_name == capture.name
                })
        }) {
            findings.push(format!(
                "{}: an owning lambda drops its capture class layout or environment parameter",
                expr.pos
            ));
        }
    }
    identities.len()
}

/// A comparable form of an owner for the count of environment identities.
fn owner_key(owner: &Owner) -> (Option<l::FunctionId>, Option<String>) {
    match owner {
        Owner::Body(id) => (*id, None),
        Owner::Default(name) => (None, Some(name.clone())),
    }
}

/// The LIR functions that can create an owned lambda.
#[derive(Clone)]
enum Owner {
    /// The instantiated function whose body holds the lambda.
    Body(Option<l::FunctionId>),
    /// The default helper of the parameter default that holds the lambda
    /// (compiler.md §371 rule 5a). Its name carries the default position.
    Default(String),
}

// Declaration order independently identifies each instantiated function in both forms.
fn owner_instance(hir: &hir::Module, target: &hir::Expr) -> Owner {
    let functions = hir
        .classes
        .iter()
        .flat_map(|class| class.ctor.iter().chain(class.methods.iter()))
        .chain(hir.functions.iter());
    for (index, function) in functions.enumerate() {
        let mut found = false;
        super::walk_statement_expression_roots(hir, &function.body, &mut |root| {
            super::walk_expr(hir, root, &mut |expr| {
                found |= std::ptr::eq(expr, target);
            });
        });
        if found {
            return Owner::Body(Some(l::FunctionId(index as u32)));
        }
        for default in function.params.iter().filter_map(|p| p.default.as_ref()) {
            super::walk_expr(hir, default, &mut |expr| {
                found |= std::ptr::eq(expr, target);
            });
            if found {
                let pos = &default.pos;
                return Owner::Default(format!("<default {}:{}:{}>", pos.file, pos.line, pos.col));
            }
        }
    }
    Owner::Body(None)
}

fn belongs_to(lir: &l::Module, owner: Owner, target: l::FunctionId) -> bool {
    let mut pending: Vec<l::FunctionId> = match owner {
        Owner::Body(owner) => owner.or(lir.initializer).into_iter().collect(),
        Owner::Default(name) => lir
            .functions
            .iter()
            .filter(|function| function.source_name == name)
            .map(|function| function.id)
            .collect(),
    };
    while let Some(id) = pending.pop() {
        for block in &lir.functions[id.0 as usize].blocks {
            for instruction in &block.instructions {
                if let l::InstructionKind::MakeClosure(child) = instruction.kind {
                    if child == target {
                        return true;
                    }
                    pending.push(child);
                }
            }
        }
    }
    false
}

#[test]
fn a_same_position_owned_lambda_cannot_hide_a_missing_environment_parameter() {
    let source = r#"
function make(): (() => i32)[] {
    const saved: i32 = 4;
    return [(): i32 => saved, (): i32 => saved];
}
export function main(): void { const fs = make(); print(`${fs[0]()}`); }
"#;
    let mut hir = subscript_compiler::check_program(&[subscript_compiler::SourceFile::new(
        "same-position.ts",
        source,
    )])
    .expect("owning lambdas check");
    let make = hir.functions.iter_mut().find(|f| f.name == "make").unwrap();
    let hir::Stmt::Return {
        value: Some(value), ..
    } = make.body.last_mut().unwrap()
    else {
        panic!("return array");
    };
    let hir::ExprKind::ArrayLit(elements) = &mut value.kind else {
        panic!("array of lambdas");
    };
    elements[1].pos = elements[0].pos.clone();
    let lir = subscript_codegen::lir::lower_module(&hir).expect("owning lambdas lower");
    let mut findings = Vec::new();
    compare(&hir, &lir, &mut findings);
    assert!(findings.is_empty(), "clean control: {findings:?}");

    let lambdas: Vec<_> = lir
        .functions
        .iter()
        .filter(|f| f.kind == l::FunctionKind::Lambda)
        .collect();
    assert_eq!(lambdas.len(), 2);
    assert_eq!(lambdas[0].pos, lambdas[1].pos);
    for lambda in &lambdas {
        assert_eq!(
            lambda.parameters[0].kind,
            l::ParameterKind::OwnedEnvironment
        );
    }
    for lambda in lambdas {
        let mut broken = lir.clone();
        broken.functions[lambda.id.0 as usize].parameters.remove(0);
        let mut findings = Vec::new();
        compare(&hir, &broken, &mut findings);
        assert!(
            findings.iter().any(|finding| finding.contains(
                "an owning lambda drops its capture class layout or environment parameter"
            )),
            "{findings:?}"
        );
    }
}

#[test]
fn a_default_helper_lambda_cannot_drop_its_environment_parameter() {
    let source = r#"
function plain(k: i32, f: () => i32 = (): i32 => k + 100): i32 { return f(); }
export function main(): void { print(`${plain(7)}`); }
"#;
    let hir = subscript_compiler::check_program(&[subscript_compiler::SourceFile::new(
        "default.ts",
        source,
    )])
    .expect("an owning default lambda checks");
    let lir = subscript_codegen::lir::lower_module(&hir).expect("an owning default lambda lowers");
    let mut findings = Vec::new();
    assert_eq!(compare(&hir, &lir, &mut findings), 1);
    assert!(findings.is_empty(), "clean control: {findings:?}");
    let lambda = lir
        .functions
        .iter()
        .find(|f| f.kind == l::FunctionKind::Lambda)
        .expect("the default lambda");
    assert_eq!(
        lambda.parameters[0].kind,
        l::ParameterKind::OwnedEnvironment
    );
    let mut broken = lir.clone();
    broken.functions[lambda.id.0 as usize].parameters.remove(0);
    let mut findings = Vec::new();
    compare(&hir, &broken, &mut findings);
    assert!(
        findings.iter().any(|finding| finding
            .contains("an owning lambda drops its capture class layout or environment parameter")),
        "{findings:?}"
    );
}

#[test]
fn a_lambda_default_helper_lambda_cannot_drop_its_environment_parameter() {
    let source = r#"
export function main(): void {
  const a = (k: i32, g: () => i32 = (): i32 => k * 4): i32 => g();
  print(`${a(2)}`);
}
"#;
    let hir = subscript_compiler::check_program(&[subscript_compiler::SourceFile::new(
        "lambda-default.ts",
        source,
    )])
    .expect("an owning lambda default checks");
    let lir = subscript_codegen::lir::lower_module(&hir).expect("an owning lambda default lowers");
    assert!(super::dropped_facts(&hir, &lir).is_empty());
    let mut findings = Vec::new();
    assert_eq!(compare(&hir, &lir, &mut findings), 1);
    let lambda = lir
        .functions
        .iter()
        .find(|f| {
            f.kind == l::FunctionKind::Lambda
                && f.parameters.first().map(|p| p.kind) == Some(l::ParameterKind::OwnedEnvironment)
        })
        .expect("the owning default lambda");
    let mut broken = lir.clone();
    broken.functions[lambda.id.0 as usize].parameters.remove(0);
    let mut findings = Vec::new();
    compare(&hir, &broken, &mut findings);
    assert!(
        findings.iter().any(|finding| finding
            .contains("an owning lambda drops its capture class layout or environment parameter")),
        "{findings:?}"
    );
}
