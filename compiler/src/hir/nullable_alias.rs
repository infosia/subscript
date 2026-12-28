//! The representation of `A | null` for a string-literal alias `A`
//! (compiler.md §407 rules 9 and 10).
//!
//! The checker types `A | null` as `Nullable(StringAlias)`, so the null
//! tests, the narrowing, and the joins of `C | null` apply. The HIR that
//! lowering reads carries no such type: [`represent`] is the one point
//! that maps it to the alias, a null of the alias to its reserved
//! discriminant, and a narrowing read to the read itself. The checker
//! calls it once, when it assembles the module.

use super::{BinOp, Callee, Expr, ExprKind, Function, HirChildMut, Module, Stmt, StringAliasDef};
use crate::types::Type;

/// The alias of `A | null`, or `None` for every other type.
fn nullable_alias(ty: &Type) -> Option<crate::types::StringAliasId> {
    match ty {
        Type::Nullable(inner, _) => match inner.as_ref() {
            Type::StringAlias(alias) => Some(*alias),
            _ => None,
        },
        _ => None,
    }
}

/// The source text of the nullable alias `ty`, as `A | null`
/// (§407 rule 11).
pub(crate) fn type_text(aliases: &[StringAliasDef], ty: &Type) -> String {
    let name = nullable_alias(ty)
        .and_then(|alias| aliases.get(alias.0))
        .map_or("A", |alias| alias.name.as_str());
    format!("{name} | null")
}

/// The position text of a type argument (§407 rule 11).
pub(crate) const TYPE_ARGUMENT: &str = "a type argument";

/// The first nested `A | null` of `ty`, with the text of its position
/// (§407 rules 7 and 11). `position` is the position of `ty` itself, or
/// `None` for a value position.
pub(crate) fn nested_position<'t>(
    ty: &'t Type,
    position: Option<&'static str>,
) -> Option<(&'static str, &'t Type)> {
    if nullable_alias(ty).is_some() {
        return position.map(|position| (position, ty));
    }
    let inner = |inner: &'t Type, position: &'static str| nested_position(inner, Some(position));
    match ty {
        Type::Func(signature) => signature
            .params
            .iter()
            .chain(std::iter::once(&signature.ret))
            .find_map(|ty| nested_position(ty, None)),
        Type::Nullable(element, _) => match element.as_ref() {
            Type::Func(_) => nested_position(element, None),
            _ => nested_position(element, position),
        },
        Type::Array(element) => inner(element, "an array element"),
        Type::FixedArray(element, _) => inner(element, "a `FixedArray` element"),
        Type::Set(element) => inner(element, "a `Set` element"),
        Type::Map(key, value) => {
            inner(key, "a `Map` key").or_else(|| inner(value, "a `Map` value"))
        }
        Type::Generator(element) | Type::IterResult(element) => {
            inner(element, "the result of a generator")
        }
        Type::AsyncHandle(element) => inner(element, "the result of an async function"),
        _ => ty
            .contained_types()
            .into_iter()
            .find_map(|ty| nested_position(ty, Some(TYPE_ARGUMENT))),
    }
}

/// Maps every `A | null` in `ty` to `A` (§407 rule 10).
fn erase(ty: &mut Type) {
    if let Some(alias) = nullable_alias(ty) {
        *ty = Type::StringAlias(alias);
        return;
    }
    match ty {
        Type::Func(signature) => {
            signature.params.iter_mut().for_each(erase);
            erase(&mut signature.ret);
        }
        Type::Nullable(inner, _)
        | Type::FixedArray(inner, _)
        | Type::Array(inner)
        | Type::Set(inner)
        | Type::Inbox(inner)
        | Type::Outbox(inner)
        | Type::Generator(inner)
        | Type::AsyncHandle(inner)
        | Type::IterResult(inner) => erase(inner),
        Type::Map(key, value) | Type::Worker(key, value) => {
            erase(key);
            erase(value);
        }
        Type::GenericUnion(members) => members.iter_mut().for_each(erase),
        _ => {}
    }
}

/// Whether `value` is the `null` literal.
fn is_null(value: &Expr) -> bool {
    matches!(value.kind, ExprKind::Null)
}

/// Whether a null value chain needs the reader's representation (§431 rule 3).
pub(crate) fn null_needs_reader(value: &Expr, reader: &Type) -> bool {
    fn representation(ty: &Type) -> (u8, Option<crate::types::StringAliasId>) {
        match ty {
            Type::Nullable(inner, _) => representation(inner),
            Type::StringAlias(id) => (0, Some(*id)),
            Type::Func(_) => (1, None),
            Type::Null => (2, None),
            Type::Str
            | Type::Object
            | Type::Class(_)
            | Type::Array(_)
            | Type::Map(_, _)
            | Type::Set(_)
            | Type::RegExp
            | Type::Worker(_, _)
            | Type::Inbox(_)
            | Type::Outbox(_)
            | Type::Generator(_)
            | Type::AsyncHandle(_) => (3, None),
            // These types have no null form in a checked value chain (§431 rule 3).
            Type::I8
            | Type::U8
            | Type::I16
            | Type::U16
            | Type::I32
            | Type::U32
            | Type::I64
            | Type::U64
            | Type::F16
            | Type::F32
            | Type::F64
            | Type::Bool
            | Type::Date
            | Type::TaskGroup
            | Type::Void
            | Type::Enum(_)
            | Type::TypeParameter(_)
            | Type::ConstrainedInstance(_)
            | Type::Interface(_)
            | Type::GenericNumber
            | Type::GenericUnion(_)
            | Type::FixedArray(_, _)
            | Type::IterResult(_)
            | Type::Error => (4, None),
        }
    }
    let differs = |ty: &Type| representation(ty) != representation(reader);
    match &value.kind {
        ExprKind::Assign { target, value, .. } => {
            differs(&target.ty) || null_needs_reader(value, reader)
        }
        ExprKind::Seq { .. } => true,
        ExprKind::Cast(inner) => differs(&value.ty) || null_needs_reader(inner, reader),
        ExprKind::Cond { then, els, .. } => {
            null_needs_reader(then, reader) || null_needs_reader(els, reader)
        }
        _ => false,
    }
}

/// Gives the value chain its alias place type (§431 rule 1).
fn type_null(value: &mut Expr, place: &Type) {
    if value.ty != Type::Null
        || (nullable_alias(place).is_none() && !null_needs_reader(value, place))
    {
        return;
    }
    match &mut value.kind {
        ExprKind::Null if nullable_alias(place).is_some() => value.ty = place.clone(),
        ExprKind::Assign { op: None, .. }
        | ExprKind::Cond { .. }
        | ExprKind::Seq { .. }
        | ExprKind::Cast(_)
        | ExprKind::Local(..)
        | ExprKind::Global(..)
        | ExprKind::Field { .. }
        | ExprKind::Index { .. }
        | ExprKind::Call { .. }
        | ExprKind::AsyncCall { .. }
        | ExprKind::AsyncHandleAwait(_) => {
            // §431 rule 3: each reader gets its null after one evaluation.
            let producer = value.clone();
            let reader = if nullable_alias(place).is_some() {
                place.clone()
            } else {
                Type::Null
            };
            value.kind = ExprKind::Seq {
                effects: vec![producer],
                value: Box::new(Expr {
                    kind: ExprKind::Null,
                    ty: reader.clone(),
                    ..value.clone()
                }),
            };
            value.ty = reader;
        }
        _ => {}
    }
}

/// Gives each `null` literal the alias that its node knows: the other
/// operand of an equality, the type of a join, the target of an
/// assignment, or the type of a declaration.
fn type_nulls_in_node(value: &mut Expr) {
    match &mut value.kind {
        ExprKind::Binary {
            op: BinOp::Eq | BinOp::Ne,
            left,
            right,
        } => {
            let (left_ty, right_ty) = (left.ty.clone(), right.ty.clone());
            type_null(left, &right_ty);
            type_null(right, &left_ty);
        }
        ExprKind::Cond { then, els, .. } => {
            type_null(then, &value.ty);
            type_null(els, &value.ty);
        }
        ExprKind::Assign {
            op: None,
            target,
            value: assigned,
            ..
        } => {
            type_null(assigned, &target.ty);
            if value.ty == Type::Null && nullable_alias(&target.ty).is_some() {
                value.ty = target.ty.clone();
            }
        }
        ExprKind::Lambda { params, .. } => {
            for parameter in params {
                if let Some(default) = &mut parameter.default {
                    type_null(default, &parameter.ty);
                }
            }
        }
        _ => {}
    }
}

/// Replaces a narrowing read of `A | null` by the read: after the erasure
/// the operand and the result are both `A`. Replaces `null as A | null`
/// by a `null` of `A | null`.
fn unwrap_narrowing(value: &mut Expr) {
    let ExprKind::Cast(inner) = &mut value.kind else {
        return;
    };
    if is_null(inner) && nullable_alias(&value.ty).is_some() {
        value.kind = ExprKind::Null;
        return;
    }
    let Some(alias) = nullable_alias(&inner.ty) else {
        return;
    };
    if value.ty != Type::StringAlias(alias) {
        return;
    }
    let ty = value.ty.clone();
    let pos = value.pos.clone();
    let mut read = std::mem::replace(
        inner.as_mut(),
        Expr {
            pending_work: None,
            kind: ExprKind::Zero,
            ty: Type::Void,
            pos,
        },
    );
    read.ty = ty;
    *value = read;
}

/// Maps a `null` of `A | null` to the reserved discriminant of `A`
/// (§407 rule 9).
fn null_constant(value: &mut Expr, aliases: &[StringAliasDef]) {
    if !is_null(value) {
        return;
    }
    let Some(alias) = nullable_alias(&value.ty) else {
        return;
    };
    let discriminant = aliases.get(alias.0).map_or(
        crate::types::ABSENT_STRING_ALIAS_DISCRIMINANT,
        StringAliasDef::absence_discriminant,
    );
    value.kind = ExprKind::Int(discriminant);
}

/// Maps the copies that a named lambda call carries: the defaults and
/// the signature of a self-call. No child list reaches them.
fn call_site_copies(value: &mut Expr, aliases: &[StringAliasDef]) {
    let ExprKind::Call { callee, .. } = &mut value.kind else {
        return;
    };
    let defaults = match callee {
        Callee::NamedLambda { defaults, .. } => Some(defaults),
        Callee::LambdaSelf {
            signature,
            defaults,
            ..
        } => {
            signature.params.iter_mut().for_each(erase);
            erase(&mut signature.ret);
            defaults.as_mut()
        }
        _ => None,
    };
    for parameter in defaults
        .into_iter()
        .flat_map(|defaults| &mut defaults.params)
    {
        if let Some(default) = &mut parameter.default {
            type_null(default, &parameter.ty);
            expression(default, None, aliases);
            super::spelling::for_each_expression_type(default, &mut |ty, _, _| erase(ty));
        }
        erase(&mut parameter.ty);
    }
}

fn expression(value: &mut Expr, ret: Option<&Type>, aliases: &[StringAliasDef]) {
    if let ExprKind::Cast(inner) = &mut value.kind {
        type_null(inner, &value.ty);
    }
    type_nulls_in_node(value);
    call_site_copies(value, aliases);
    unwrap_narrowing(value);
    null_constant(value, aliases);
    let lambda_ret = match &value.kind {
        ExprKind::Lambda { ret, .. } => Some(ret.clone()),
        _ => None,
    };
    let ret = lambda_ret.as_ref().or(ret);
    for child in value.children_mut() {
        match child {
            HirChildMut::Expr(child) => expression(child, ret, aliases),
            HirChildMut::Stmt(child) => statement(child, ret, aliases),
        }
    }
}

fn statement(value: &mut Stmt, ret: Option<&Type>, aliases: &[StringAliasDef]) {
    match value {
        Stmt::Switch { disc, cases, .. } => {
            for test in cases.iter_mut().filter_map(|case| case.test.as_mut()) {
                type_null(test, &disc.ty);
            }
        }
        Stmt::Let { ty, init, .. } => type_null(init, ty),
        Stmt::Return {
            value: Some(result),
            ..
        } => {
            if let Some(ret) = ret {
                type_null(result, ret);
            }
        }
        _ => {}
    }
    for child in value.children_mut() {
        match child {
            HirChildMut::Expr(child) => expression(child, ret, aliases),
            HirChildMut::Stmt(child) => statement(child, ret, aliases),
        }
    }
}

fn function(declared: &mut Function, aliases: &[StringAliasDef]) {
    for parameter in &mut declared.params {
        if let Some(default) = &mut parameter.default {
            type_null(default, &parameter.ty);
            expression(default, None, aliases);
        }
    }
    let ret = declared.ret.clone();
    for value in &mut declared.body {
        statement(value, Some(&ret), aliases);
    }
}

fn place(value: &mut Expr, ty: &Type, aliases: &[StringAliasDef]) {
    type_null(value, ty);
    expression(value, None, aliases);
}

/// Maps the module to the representation of §407 rule 10: no type holds
/// `A | null`, and each `null` of `A | null` is the reserved discriminant.
pub(crate) fn represent(module: &mut Module) -> Vec<crate::diag::Pos> {
    let aliases = module.string_aliases.clone();
    for class in &mut module.classes {
        for field in &mut class.fields {
            if let Some(init) = &mut field.init {
                place(init, &field.ty, &aliases);
            }
        }
        if let Some(constructor) = &mut class.ctor {
            function(constructor, &aliases);
        }
        for method in &mut class.methods {
            function(method, &aliases);
        }
    }
    for global in &mut module.globals {
        place(&mut global.init, &global.ty, &aliases);
    }
    for declared in &mut module.functions {
        function(declared, &aliases);
    }
    for value in &mut module.top_level {
        statement(value, None, &aliases);
    }
    let hits = super::nullable_alias_flow::null_flows(module);
    super::spelling::for_each_type(module, &mut |ty, _, _| erase(ty));
    hits
}
