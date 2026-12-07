//! Explicit nullable value conversions (§409).
use std::collections::HashMap;

use super::{AsyncCallee, Symbol};
use super::{Callee, Expr, ExprKind, Function, Module, Param, Stmt};
use crate::types::Type;

/// The parameter types of each declared function, method, and
/// constructor, by symbol.
struct Signatures<'m> {
    module: &'m Module,
    functions: HashMap<&'m Symbol, &'m [Param]>,
}

impl<'m> Signatures<'m> {
    fn new(module: &'m Module) -> Self {
        let functions = module
            .functions
            .iter()
            .chain(
                module
                    .classes
                    .iter()
                    .flat_map(|class| class.methods.iter().chain(&class.ctor)),
            )
            .map(|declared| (&declared.symbol, declared.params.as_slice()))
            .collect();
        Self { module, functions }
    }

    fn function(&self, symbol: &Symbol) -> Vec<Type> {
        self.functions
            .get(symbol)
            .map(|params| params.iter().map(|param| param.ty.clone()).collect())
            .unwrap_or_default()
    }

    /// Declared parameters, including the §83 operation table.
    fn callee(&self, callee: &Callee, args: &[Expr]) -> Vec<Type> {
        match callee {
            Callee::Func(symbol) => self.function(symbol),
            Callee::Method { name, .. } if !self.function(name).is_empty() => self.function(name),
            Callee::Foreign(name) => self
                .module
                .foreign_fns
                .iter()
                .find(|f| f.name == *name)
                .map(|f| f.params.iter().zip(args).map(|(p, argument)| {
                    // §33.5: a foreign pointer argument borrows its storage.
                    if matches!(&p.ty, Type::Nullable(inner, _) if inner.as_ref() == &argument.ty)
                        && matches!(argument.ty, Type::Class(id) if self.module.classes.get(id.0).is_some_and(|c| c.is_boundary)) {
                        argument.ty.clone()
                    } else { p.ty.clone() }
                }).collect())
                .unwrap_or_default(),
            Callee::Value(value) | Callee::NamedLambda { value, .. } => function_params(&value.ty),
            Callee::LambdaSelf { signature, .. } => signature.params.clone(),
            Callee::Standard(operation) => self.module.operation_signatures.iter()
                .find(|signature| signature.target == super::OperationSignatureTarget::Standard(*operation))
                .map(|signature| signature.parameter_types.clone()).unwrap_or_default(),
            Callee::Method { .. }
            | Callee::Ambient(_)
            | Callee::ContextBytes { .. }
            | Callee::Math(_)
            | Callee::Num(_)
            | Callee::Date(_)
            | Callee::Json(_)
            | Callee::Text(_)
            | Callee::Str(_)
            | Callee::Regex(_)
            | Callee::Arr(_)
            | Callee::Map(_)
            | Callee::Set(_)
            | Callee::Worker(_) => {
                let Some((target, prefix)) = super::operation_signature_target(callee) else {
                    return Vec::new();
                };
                let n = usize::from(prefix.is_some());
                self.module.operation_signatures.iter().find(|s| s.target == target
                    && s.parameter_types.len() == args.len() + n
                    && prefix.is_none_or(|p| s.parameter_types.first() == Some(p))
                    && s.parameter_types[n..].iter().zip(args).all(|(p,a)| p == &a.ty || matches!(p, Type::Nullable(inner, _) if inner.as_ref() == &a.ty || a.ty == Type::Null)))
                    .map(|s| s.parameter_types[n..].to_vec()).unwrap_or_default()
            }
        }
    }

    fn async_callee(&self, callee: &AsyncCallee) -> Vec<Type> {
        match callee {
            AsyncCallee::Function(symbol) | AsyncCallee::Method { name: symbol, .. } => {
                self.function(symbol)
            }
        }
    }

    fn constructor(&self, class: usize) -> Vec<Type> {
        self.module
            .classes
            .get(class)
            .map(|class| match &class.ctor {
                Some(ctor) => ctor.params.iter().map(|param| param.ty.clone()).collect(),
                None => class.fields.iter().map(|field| field.ty.clone()).collect(),
            })
            .unwrap_or_default()
    }

    fn fields(&self, class: usize) -> Vec<Type> {
        self.module
            .classes
            .get(class)
            .map(|class| class.fields.iter().map(|field| field.ty.clone()).collect())
            .unwrap_or_default()
    }
}

fn function_params(ty: &Type) -> Vec<Type> {
    match ty {
        Type::Func(signature) => signature.params.clone(),
        Type::Nullable(inner, _) => function_params(inner),
        _ => Vec::new(),
    }
}

fn element(ty: &Type) -> Option<Type> {
    match ty {
        Type::Array(element) | Type::FixedArray(element, _) => Some(element.as_ref().clone()),
        _ => None,
    }
}

/// Explicit conversions at the flow sites of §409 rule 8.
struct Walk<'m> {
    signatures: Signatures<'m>,
    spread_elements: Vec<Type>,
}

impl Walk<'_> {
    fn flow(&mut self, value: &mut Expr, place: &Type) {
        if matches!(place, Type::Nullable(inner, _) if inner.as_ref() == &value.ty)
            && matches!(value.ty, Type::Class(id) if self.signatures.module.classes.get(id.0).is_some_and(|c| c.is_value))
        {
            if let ExprKind::Cond { then, els, .. } = &mut value.kind {
                self.flow(then, place);
                self.flow(els, place);
                value.ty = place.clone();
                return;
            }
            let inner = value.clone();
            value.ty = place.clone();
            value.kind = ExprKind::BoxValue(Box::new(inner));
        }
    }

    fn flows<'e>(&mut self, values: impl IntoIterator<Item = &'e mut Expr>, places: &[Type]) {
        for (value, place) in values.into_iter().zip(places) {
            self.flow(value, place);
        }
    }

    fn params(&mut self, params: &mut [Param]) {
        for param in params {
            if let Some(default) = &mut param.default {
                self.flow(default, &param.ty);
                self.expression(default, None);
            }
        }
    }

    /// The flows of one node into its places. The match has no wildcard,
    /// so a new form of the HIR states its flows here.
    fn node(&mut self, value: &mut Expr, ret: Option<&Type>) {
        match &mut value.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Str(_)
            | ExprKind::This
            | ExprKind::Local(..)
            | ExprKind::Global(..)
            | ExprKind::FuncRef(_)
            | ExprKind::LambdaMember(_)
            | ExprKind::EnumMember { .. }
            | ExprKind::Zero
            | ExprKind::Unassigned
            | ExprKind::RawNew { .. }
            | ExprKind::AsyncSuspend
            | ExprKind::Yield(None)
            | ExprKind::Unary { .. }
            | ExprKind::AbsenceTest { .. }
            | ExprKind::Field { .. }
            | ExprKind::Length(_)
            | ExprKind::Index { .. }
            | ExprKind::Template(_)
            | ExprKind::TaskGroup { .. }
            | ExprKind::AsyncAll { .. }
            | ExprKind::AsyncHandleAwait(_)
            | ExprKind::AsyncHandleTransfer { .. } => {}
            ExprKind::Null | ExprKind::BoxValue(_) => {}
            ExprKind::Binary { .. } => {}
            ExprKind::Assign {
                op, target, value, ..
            } => {
                if op.is_none() {
                    self.flow(value, target.storage_type(&self.signatures.module.classes));
                }
            }
            ExprKind::Cast(inner) => self.flow(inner, &value.ty),
            ExprKind::Call {
                callee,
                args,
                box_fill,
                ..
            } => {
                let places = self.signatures.callee(callee, args);
                if matches!(callee, Callee::Arr(super::ArrFn::Fill)) && args.len() >= 2
                    && places.get(1).is_some_and(|place| matches!(place, Type::Nullable(inner, _) if inner.as_ref() == &args[1].ty))
                    && matches!(args[1].ty, Type::Class(id) if self.signatures.module.classes[id.0].is_value)
                { *box_fill = true; } else { self.flows(args, &places); }
                if let Some(defaults) = match callee {
                    Callee::NamedLambda { defaults, .. } => Some(defaults),
                    Callee::LambdaSelf { defaults, .. } => defaults.as_mut(),
                    _ => None,
                } {
                    self.params(&mut defaults.params);
                }
            }
            ExprKind::New { class, args } => {
                let places = self.signatures.constructor(class.0);
                self.flows(args, &places);
            }
            ExprKind::DescriptorLit { class, fields } => {
                let places = self.signatures.fields(class.0);
                for (field, place) in fields.iter_mut().zip(&places) {
                    if let Some(field) = field {
                        self.flow(field, place);
                    }
                }
            }
            ExprKind::ArrayLit(elements) => {
                if let Some(place) = element(&value.ty) {
                    elements.iter_mut().for_each(|item| self.flow(item, &place));
                }
            }
            ExprKind::ArraySpreadLit(elements) => {
                if let Some(place) = element(&value.ty) {
                    for item in elements {
                        if item.spread.is_none() {
                            self.flow(&mut item.expr, &place);
                        } else if let Some(source) = element(&item.expr.ty) {
                            item.box_value = matches!(&place, Type::Nullable(inner, _) if inner.as_ref() == &source)
                                && matches!(source, Type::Class(id) if self.signatures.module.classes.get(id.0).is_some_and(|c| c.is_value));
                            if item.box_value {
                                self.spread_elements.push(place.clone());
                            }
                        }
                    }
                }
            }
            ExprKind::Lambda { params, .. } => {
                for param in params {
                    if let Some(default) = &mut param.default {
                        self.flow(default, &param.ty);
                    }
                }
            }
            ExprKind::Yield(Some(yielded)) => {
                if let Some(Type::Generator(place)) = ret {
                    self.flow(yielded, place);
                }
            }
            ExprKind::AsyncCall { callee, args }
            | ExprKind::AsyncHandleCreate { callee, args, .. } => {
                let places = self.signatures.async_callee(callee);
                self.flows(args, &places);
            }
            ExprKind::Cond { then, els, .. } => {
                self.flow(then, &value.ty);
                self.flow(els, &value.ty);
            }
            ExprKind::Seq { value: result, .. } => self.flow(result, &value.ty),
        }
    }

    fn expression(&mut self, value: &mut Expr, ret: Option<&Type>) {
        self.node(value, ret);
        let lambda_ret = match &value.kind {
            ExprKind::Lambda { ret, .. } => Some(ret.clone()),
            _ => None,
        };
        let ret = lambda_ret.as_ref().or(ret);
        for child in value.children_mut() {
            match child {
                super::HirChildMut::Expr(child) => self.expression(child, ret),
                super::HirChildMut::Stmt(child) => self.statement(child, ret),
            }
        }
    }

    fn statement(&mut self, value: &mut Stmt, ret: Option<&Type>) {
        match value {
            Stmt::Let { ty, init, .. } => self.flow(init, ty),
            Stmt::Return {
                value: Some(result),
                ..
            } => {
                if let Some(ret) = ret {
                    self.flow(result, ret);
                }
            }
            Stmt::Switch { disc, cases, .. } => {
                for test in cases.iter_mut().filter_map(|case| case.test.as_mut()) {
                    self.flow(test, &disc.ty);
                }
            }
            Stmt::Expr(_)
            | Stmt::Return { value: None, .. }
            | Stmt::If { .. }
            | Stmt::While { .. }
            | Stmt::DoWhile { .. }
            | Stmt::For { .. }
            | Stmt::ForOf { .. }
            | Stmt::GeneratorForOf { .. }
            | Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::Block(_)
            | Stmt::Throw { .. }
            | Stmt::Try { .. }
            | Stmt::Using { .. } => {}
        }
        for child in value.children_mut() {
            match child {
                super::HirChildMut::Expr(child) => self.expression(child, ret),
                super::HirChildMut::Stmt(child) => self.statement(child, ret),
            }
        }
    }

    fn function(&mut self, declared: &mut Function) {
        self.params(&mut declared.params);
        for value in &mut declared.body {
            self.statement(value, Some(&declared.ret));
        }
    }
}

/// Places the explicit value boxes required by §409 rule 8.
pub(crate) fn represent(module: &mut Module) {
    let signatures = module.clone();
    let mut walk = Walk {
        signatures: Signatures::new(&signatures),
        spread_elements: Vec::new(),
    };
    for class in &mut module.classes {
        for field in &mut class.fields {
            if let Some(init) = &mut field.init {
                walk.flow(init, &field.ty);
                walk.expression(init, None);
            }
        }
        for declared in class.ctor.iter_mut().chain(&mut class.methods) {
            walk.function(declared);
        }
    }
    for global in &mut module.globals {
        walk.flow(&mut global.init, &global.ty);
        walk.expression(&mut global.init, None);
    }
    for declared in &mut module.functions {
        walk.function(declared);
    }
    for value in &mut module.top_level {
        walk.statement(value, None);
    }
    for element in walk.spread_elements {
        let signature = super::OperationSignature {
            target: super::OperationSignatureTarget::BuiltinMethod(super::BuiltinMethod::ArrayPush),
            parameter_types: vec![Type::Array(Box::new(element.clone())), element],
            return_type: Some(Type::I32),
        };
        if !module.operation_signatures.contains(&signature) {
            module.operation_signatures.push(signature);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn standard_argument_uses_declared_operation_signature() {
        use super::*;
        use crate::hir::{OperationSignature, OperationSignatureTarget, StandardHostOperation};
        use crate::{check_program, SourceFile};
        let mut module = check_program(&[SourceFile::entry("standard.ts", "@ValueType class V { n: i32 = 1; } function take(v: V | null): void {} export function main(): void { take(new V()); }")]).expect("flow checks");
        let main = module
            .functions
            .iter_mut()
            .find(|f| f.symbol.source_name() == "main")
            .expect("main");
        let Stmt::Expr(call) = &mut main.body[0] else {
            panic!("call statement")
        };
        let ExprKind::Call { callee, args, .. } = &mut call.kind else {
            panic!("call")
        };
        let nullable = args[0].ty.clone();
        let ExprKind::BoxValue(inner) = &args[0].kind else {
            panic!("positive box")
        };
        args[0] = *inner.clone();
        *callee = Callee::Standard(StandardHostOperation::ReadText);
        module.operation_signatures.push(OperationSignature {
            target: OperationSignatureTarget::Standard(StandardHostOperation::ReadText),
            parameter_types: vec![nullable],
            return_type: Some(Type::Str),
        });
        represent(&mut module);
        let main = module
            .functions
            .iter()
            .find(|f| f.symbol.source_name() == "main")
            .expect("main");
        let Stmt::Expr(call) = &main.body[0] else {
            panic!("call statement")
        };
        let ExprKind::Call { args, .. } = &call.kind else {
            panic!("call")
        };
        assert!(matches!(args[0].kind, ExprKind::BoxValue(_)));
    }
}
