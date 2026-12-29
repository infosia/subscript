//! The total checks of null and alias representation flows (compiler.md
//! §407 rule 10 and §431 rule 4).
//!
//! After [`super::nullable_alias::represent`], a `null` reaches an alias
//! place only as the reserved discriminant. This check derives each flow
//! of a value into a place from the form of the node alone: a
//! conversion, a store, an argument, a result, an arm of a join, and an
//! operand of an equality. It does not read the list of places that the
//! mapping reads. A value of the type `null` that flows into a place of
//! an alias type is a hit. An alias value read by another representation
//! is also a hit.

use super::declared_signatures::DeclaredSignatures;

use super::{AsyncCallee, BinOp};
use super::{Callee, Expr, ExprKind, Function, Module, Param, Stmt};
use crate::diag::Pos;
use crate::types::Type;

struct Signatures<'m> {
    module: &'m Module,
    declared: DeclaredSignatures<'m>,
}

impl<'m> Signatures<'m> {
    fn new(module: &'m Module) -> Self {
        Self {
            module,
            declared: DeclaredSignatures::new(module),
        }
    }

    /// The reader types of declared calls and array operations with element
    /// readers. Other standard, builtin, and foreign calls give none.
    fn callee(&self, callee: &Callee, args: &[Expr]) -> Vec<Type> {
        match callee {
            Callee::Func(symbol) => self.declared.function(symbol),
            Callee::Method { recv, name } => match recv.ty {
                Type::Class(id) => self.declared.method(id.0, name).unwrap_or_default(),
                Type::Array(ref inner) if name.source_name() == "push" => vec![(**inner).clone()],
                _ => Vec::new(),
            },
            Callee::Value(value) | Callee::NamedLambda { value, .. } => function_params(&value.ty),
            Callee::LambdaSelf { signature, .. } => signature.params.clone(),
            Callee::Arr(
                super::ArrFn::Fill
                | super::ArrFn::Unshift
                | super::ArrFn::IndexOf
                | super::ArrFn::LastIndexOf
                | super::ArrFn::Includes,
            ) => {
                let mut places = args.iter().map(|arg| arg.ty.clone()).collect::<Vec<_>>();
                if let Some(item) = args.first().and_then(|arg| element(&arg.ty)) {
                    if let Some(place) = places.get_mut(1) {
                        *place = item;
                    }
                }
                places
            }
            Callee::Standard(_)
            | Callee::Foreign(_)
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
            | Callee::Worker(_) => Vec::new(),
        }
    }

    fn async_callee(&self, callee: &AsyncCallee) -> Vec<Type> {
        match callee {
            AsyncCallee::Function(symbol) => self.declared.function(symbol),
            AsyncCallee::Method { class, name, .. } => {
                self.declared.method(class.0, name).unwrap_or_default()
            }
        }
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
        Type::Array(element) | Type::FixedArray(element, _) | Type::Set(element) => {
            Some(element.as_ref().clone())
        }
        Type::Str => Some(Type::Str),
        _ => None,
    }
}

/// The walk: each hit is the position of a value of the type `null` in
/// an alias place, or of a `null` literal of an alias type.
struct Walk<'m> {
    signatures: Signatures<'m>,
    hits: Vec<Pos>,
    switches_only: bool,
    zeros_only: bool,
}

fn alias(ty: &Type) -> Option<crate::types::StringAliasId> {
    match ty {
        Type::StringAlias(id) => Some(*id),
        Type::Nullable(inner, _) => alias(inner),
        _ => None,
    }
}

impl Walk<'_> {
    fn flow(&mut self, value: &Expr, place: &Type) {
        if !self.zeros_only
            && !self.switches_only
            && ((alias(place).is_some() && value.ty == Type::Null)
                || (alias(&value.ty).is_some() && alias(&value.ty) != alias(place)))
        {
            self.hits.push(value.pos.clone());
        }
    }

    fn flows<'e>(&mut self, values: impl IntoIterator<Item = &'e Expr>, places: &[Type]) {
        for (value, place) in values.into_iter().zip(places) {
            self.flow(value, place);
        }
    }

    fn params(&mut self, params: &[Param]) {
        for param in params {
            if let Some(default) = &param.default {
                self.flow(default, &param.ty);
                self.expression(default, None);
            }
        }
    }

    /// The flows of one node into its places. The match has no wildcard,
    /// so a new form of the HIR states its flows here.
    fn node(&mut self, value: &Expr, ret: Option<&Type>) {
        if self.switches_only {
            return;
        }
        match &value.kind {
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
            ExprKind::Null => {
                if matches!(value.ty, Type::StringAlias(_)) {
                    self.hits.push(value.pos.clone());
                }
            }
            ExprKind::Binary { op, left, right } => {
                if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::StrEq | BinOp::StrNe) {
                    if right.ty != Type::Null {
                        self.flow(left, &right.ty);
                    }
                    if left.ty != Type::Null {
                        self.flow(right, &left.ty);
                    }
                }
            }
            ExprKind::Assign {
                op, target, value, ..
            } => {
                if op.is_none() {
                    self.flow(value, &target.ty);
                }
            }
            ExprKind::BoxValue(_) => {}
            ExprKind::Cast(inner) => {
                // §43 and §259: the explicit alias-to-string conversion.
                if (value.ty != Type::Str && value.ty != Type::nullable(Type::Str))
                    || alias(&inner.ty).is_none()
                {
                    self.flow(inner, &value.ty);
                }
            }
            ExprKind::Call { callee, args, .. } => {
                let places = self.signatures.callee(callee, args);
                self.flows(args, &places);
                if let Some(defaults) = callee.lambda_defaults() {
                    self.params(&defaults.params);
                }
            }
            ExprKind::New { class, args } => {
                // A class with no declared constructor has no alias parameter place here.
                let places = if self
                    .signatures
                    .module
                    .classes
                    .get(class.0)
                    .is_some_and(|c| c.ctor.is_some())
                {
                    self.signatures.declared.constructor(class.0)
                } else {
                    Vec::new()
                };
                self.flows(args, &places);
            }
            ExprKind::DescriptorLit { class, fields } => {
                let places = self.signatures.declared.fields(class.0);
                for (field, place) in fields.iter().zip(&places) {
                    if let Some(field) = field {
                        self.flow(field, place);
                    }
                }
            }
            ExprKind::ArrayLit(elements) => {
                if let Some(place) = element(&value.ty) {
                    elements.iter().for_each(|item| self.flow(item, &place));
                }
            }
            ExprKind::ArraySpreadLit(elements) => {
                if let Some(place) = element(&value.ty) {
                    for item in elements {
                        if item.spread.is_none() {
                            self.flow(&item.expr, &place);
                        } else if let Some(source) = element(&item.expr.ty) {
                            if super::nullable_alias::representation(&source)
                                != super::nullable_alias::representation(&place)
                                && !item.box_value
                            {
                                self.hits.push(item.expr.pos.clone());
                            }
                        }
                    }
                }
            }
            ExprKind::Lambda { params, .. } => {
                for param in params {
                    if let Some(default) = &param.default {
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
            ExprKind::Prefix { value: result, .. } | ExprKind::Seq { value: result, .. } => {
                self.flow(result, &value.ty)
            }
        }
    }

    fn expression(&mut self, value: &Expr, ret: Option<&Type>) {
        if self.zeros_only {
            if let ExprKind::Call { callee, .. } = &value.kind {
                if let Some(defaults) = callee.lambda_defaults() {
                    self.params(&defaults.params);
                }
            }
            if matches!(value.kind, ExprKind::Zero)
                && matches!(&value.ty, Type::Nullable(inner, _) if matches!(inner.as_ref(), Type::StringAlias(_)))
            {
                self.hits.push(value.pos.clone());
            }
        } else {
            self.node(value, ret);
        }
        let lambda_ret = match &value.kind {
            ExprKind::Lambda { ret, .. } => Some(ret),
            _ => None,
        };
        let ret = lambda_ret.or(ret);
        for child in value.children() {
            match child {
                super::HirChild::Expr(child) => self.expression(child, ret),
                super::HirChild::Stmt(child) => self.statement(child, ret),
            }
        }
    }

    fn statement(&mut self, value: &Stmt, ret: Option<&Type>) {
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
            Stmt::Switch { disc, cases, pos } => {
                if self.switches_only
                    && !self.zeros_only
                    && matches!(
                        disc.ty.nullable_switch_discriminant(),
                        Some(crate::types::Type::StringAlias(_))
                    )
                    && !crate::alias_switch_has_all_labels(&disc.ty, cases)
                    && !cases.iter().any(|case| case.test.is_none())
                {
                    self.hits.push(pos.clone());
                }
                for test in cases.iter().filter_map(|case| case.test.as_ref()) {
                    self.flow(test, &disc.ty);
                }
            }
            _ => {}
        }
        for child in value.children() {
            match child {
                super::HirChild::Expr(child) => self.expression(child, ret),
                super::HirChild::Stmt(child) => self.statement(child, ret),
            }
        }
    }

    fn function(&mut self, declared: &Function) {
        self.params(&declared.params);
        for value in &declared.body {
            self.statement(value, Some(&declared.ret));
        }
    }
}

/// The position of each `null` that reaches an alias place with no
/// reserved discriminant (§407 rule 10), or an unconverted container copy (§433 rule 7).
pub(crate) fn null_flows(module: &Module) -> Vec<Pos> {
    check(module, false, false)
}

/// Checks the nullable switch exit before type erasure (§428 rule 9).
pub(crate) fn switch_exits(module: &Module) -> Vec<Pos> {
    check(module, true, false)
}

fn check(module: &Module, switches_only: bool, zeros_only: bool) -> Vec<Pos> {
    if module.string_aliases.is_empty() && (switches_only || zeros_only) {
        return Vec::new();
    }
    let mut walk = Walk {
        signatures: Signatures::new(module),
        hits: Vec::new(),
        switches_only,
        zeros_only,
    };
    for class in &module.classes {
        for field in &class.fields {
            if let Some(init) = &field.init {
                walk.flow(init, &field.ty);
                walk.expression(init, None);
            }
        }
        for declared in class.ctor.iter().chain(&class.methods) {
            walk.function(declared);
        }
    }
    for global in &module.globals {
        walk.flow(&global.init, &global.ty);
        walk.expression(&global.init, None);
    }
    for declared in &module.functions {
        walk.function(declared);
    }
    for value in &module.top_level {
        walk.statement(value, None);
    }
    walk.hits
}

/// Finds invalid zeros before nullable alias erasure (§429 rule 3).
pub(crate) fn nullable_zeros(module: &Module) -> Vec<Pos> {
    check(module, false, true)
}
