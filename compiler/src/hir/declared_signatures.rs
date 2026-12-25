//! Declared parameter lookup (compiler.md §411).
use std::collections::HashMap;

use super::{Module, Param, Symbol};
use crate::types::Type;

/// Declared signatures, with method keys that include the class.
pub(super) struct DeclaredSignatures<'m> {
    module: &'m Module,
    functions: HashMap<&'m Symbol, &'m [Param]>,
    methods: HashMap<(usize, &'m Symbol), &'m [Param]>,
}

impl<'m> DeclaredSignatures<'m> {
    /// Builds the lookup from module declarations.
    pub(super) fn new(module: &'m Module) -> Self {
        let functions = module
            .functions
            .iter()
            .map(|f| (&f.symbol, f.params.as_slice()))
            .collect();
        let methods = module
            .classes
            .iter()
            .enumerate()
            .flat_map(|(id, class)| {
                class
                    .methods
                    .iter()
                    .map(move |f| ((id, &f.symbol), f.params.as_slice()))
            })
            .collect();
        Self {
            module,
            functions,
            methods,
        }
    }

    /// Returns the parameters of a function.
    pub(super) fn function(&self, symbol: &Symbol) -> Vec<Type> {
        self.functions
            .get(symbol)
            .map(|p| p.iter().map(|p| p.ty.clone()).collect())
            .unwrap_or_default()
    }

    /// Returns the parameters of a method declared in the class.
    pub(super) fn method(&self, class: usize, symbol: &Symbol) -> Option<Vec<Type>> {
        self.methods
            .get(&(class, symbol))
            .map(|p| p.iter().map(|p| p.ty.clone()).collect())
    }

    /// Returns constructor parameters, or field types for an implicit constructor.
    pub(super) fn constructor(&self, class: usize) -> Vec<Type> {
        self.module
            .classes
            .get(class)
            .map(|class| match &class.ctor {
                Some(ctor) => ctor.params.iter().map(|param| param.ty.clone()).collect(),
                None => class.fields.iter().map(|field| field.ty.clone()).collect(),
            })
            .unwrap_or_default()
    }

    /// Returns the declared field types.
    pub(super) fn fields(&self, class: usize) -> Vec<Type> {
        self.module
            .classes
            .get(class)
            .map(|class| class.fields.iter().map(|field| field.ty.clone()).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hir::{ExprKind, Stmt};
    use crate::{check_program, SourceFile};

    fn module(classes: &str, body: &str) -> Module {
        let source = format!("@ValueType class V {{ n: i32 = 1; }} {classes} export function main(): void {{ {body} }}");
        check_program(&[SourceFile::entry("methods.ts", &source)]).expect("source checks")
    }

    fn assert_arguments(module: &Module, boxes: &[bool]) {
        let main = module
            .functions
            .iter()
            .find(|f| f.symbol.source_name() == "main")
            .expect("main");
        let actual: Vec<bool> = main
            .body
            .iter()
            .filter_map(|stmt| {
                let Stmt::Expr(expr) = stmt else {
                    return None;
                };
                let ExprKind::Call { args, .. } = &expr.kind else {
                    return None;
                };
                Some(matches!(args[0].kind, ExprKind::BoxValue(_)))
            })
            .collect();
        assert_eq!(actual, boxes);
    }

    #[test]
    fn nullable_method_before_value_method() {
        let m = module(
            "class A { read(v: V | null): void {} } class B { read(v: V): void {} }",
            "new A().read(new V()); new B().read(new V());",
        );
        assert_arguments(&m, &[true, false]);
    }

    #[test]
    fn value_method_before_nullable_method() {
        let m = module(
            "class B { read(v: V): void {} } class A { read(v: V | null): void {} }",
            "new A().read(new V()); new B().read(new V());",
        );
        assert_arguments(&m, &[true, false]);
    }

    #[test]
    fn array_push_uses_element_type() {
        let m = module(
            "class Stack { push(n: i32): void {} }",
            "const a: (V | null)[] = []; a.push(new V());",
        );
        assert_arguments(&m, &[true]);
    }

    #[test]
    fn method_key_contains_class() {
        let m = module(
            "class A { read(v: V | null): void {} } class B { read(v: V): void {} }",
            "",
        );
        let a = m.classes.iter().position(|c| c.name == "A").expect("A");
        let b = m.classes.iter().position(|c| c.name == "B").expect("B");
        let method = &m.classes[a].methods[0];
        let lookup = DeclaredSignatures::new(&m);
        assert_eq!(
            lookup.method(a, &method.symbol),
            Some(vec![method.params[0].ty.clone()])
        );
        assert_eq!(
            lookup.method(b, &method.symbol),
            Some(vec![m.classes[b].methods[0].params[0].ty.clone()])
        );
        assert_ne!(
            lookup.method(a, &method.symbol),
            lookup.method(b, &method.symbol)
        );
        assert_eq!(lookup.method(usize::MAX, &method.symbol), None);
    }
}
