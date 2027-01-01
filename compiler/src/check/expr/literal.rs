//! Checks literals, template strings, and identifier references.

use crate::check::rejection::RejectionSite;
use oxc_allocator::CloneIn;
use oxc_ast::ast;
use oxc_span::GetSpan;

use crate::check::{Checker, FnCtx, ScopeItem};
use crate::diag::Pos;
use crate::hir::{self, Callee, ExprKind, RegexFn, TplPart};
use crate::types::Type;

use super::{path_key, synthesized_int_range};

/// C4: a numeric literal spelled with a `.` or a decimal exponent is
/// fractional.
fn is_fractional(n: &ast::NumericLiteral) -> bool {
    let raw: &str = n.raw.as_ref().map(|a| a.as_ref()).unwrap_or("");
    let hex = raw.starts_with("0x") || raw.starts_with("0X");
    raw.contains('.') || (!hex && (raw.contains('e') || raw.contains('E')))
}

/// The flag text keeps source order in the HIR (compiler.md §341 rule 5).
fn regex_literal_flags(regex: &ast::RegExpLiteral<'_>) -> String {
    regex
        .raw
        .as_ref()
        .and_then(|raw| raw.rsplit_once('/').map(|(_, flags)| flags.to_owned()))
        .unwrap_or_else(|| regex.regex.flags.to_string())
}

/// The type that C4 gives a literal with no context (`compiler.md`
/// §198.1 rule 6): `i32` or `f64` for a numeric literal, also under a
/// unary minus as the checker folds it, `string`, or `boolean`. Any
/// other expression gives `None`.
pub(in crate::check) fn literal_default_type(expr: &ast::Expression) -> Option<Type> {
    let mut expr = expr;
    while let ast::Expression::ParenthesizedExpression(paren) = expr {
        expr = &paren.expression;
    }
    if let ast::Expression::UnaryExpression(unary) = expr {
        if unary.operator != ast::UnaryOperator::UnaryNegation {
            return None;
        }
        let mut argument = &unary.argument;
        while let ast::Expression::ParenthesizedExpression(paren) = argument {
            argument = &paren.expression;
        }
        return match argument {
            ast::Expression::NumericLiteral(n) => Some(numeric_literal_type(n)),
            _ => None,
        };
    }
    match expr {
        ast::Expression::NumericLiteral(n) => Some(numeric_literal_type(n)),
        ast::Expression::StringLiteral(_) => Some(Type::Str),
        ast::Expression::BooleanLiteral(_) => Some(Type::Bool),
        _ => None,
    }
}

/// A numeric value that takes its type from its place: a literal, or a
/// name that stands for a literal (compiler.md §364 rule 4, §367 rule 2).
#[derive(Debug, Clone)]
pub(in crate::check) struct PlacedNumber {
    /// The spelling that a range diagnostic names.
    pub spelling: String,
    /// The `f64` view, which a float place reads.
    pub value: f64,
    /// True for a literal spelled with a `.` or a decimal exponent.
    pub fractional: bool,
    /// The exact value of a spelling (§56.1): `Some(None)` for a spelling
    /// outside `i128`, and `None` for a synthesized node with no spelling.
    pub exact: Option<Option<i128>>,
}

impl PlacedNumber {
    /// The numeric literal `n`, with a `-` before it if `negate` is true.
    pub(in crate::check) fn of_literal(n: &ast::NumericLiteral, negate: bool) -> Self {
        PlacedNumber {
            spelling: n.raw.as_deref().unwrap_or("").to_string(),
            value: if negate { -n.value } else { n.value },
            fractional: is_fractional(n),
            exact: n
                .raw
                .as_deref()
                .map(|raw| crate::check::parse_integer_spelling(raw, negate)),
        }
    }

    /// The literal with a `-` before it: the value and the spelling have
    /// the other sign (compiler.md §367 rule 3).
    pub(in crate::check) fn negated(&self) -> Self {
        let spelling = match self.spelling.strip_prefix('-') {
            Some(positive) => positive.to_string(),
            None => format!("-{}", self.spelling),
        };
        PlacedNumber {
            spelling,
            value: -self.value,
            fractional: self.fractional,
            exact: self
                .exact
                .map(|exact| exact.and_then(|value| value.checked_neg())),
        }
    }

    /// The type of the literal where its place gives no numeric type
    /// (C4): `f64` for a fractional literal, and `i32` for each other.
    pub(in crate::check) fn default_type(&self) -> Type {
        if self.fractional {
            Type::F64
        } else {
            Type::I32
        }
    }
}

fn numeric_literal_type(n: &ast::NumericLiteral) -> Type {
    if is_fractional(n) {
        Type::F64
    } else {
        Type::I32
    }
}

impl<'p> Checker<'p> {
    /// §195.7 and §450: both absence tokens share the literal.
    pub(in crate::check) fn null_literal(&self, pos: Pos) -> hir::Expr {
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Null,
            ty: Type::Null,
            pos,
        }
    }

    pub(in crate::check) fn check_lit(
        &mut self,
        lit: &oxc_ast::ast::Expression<'_>,
        ctx: Option<&Type>,
        pos: Pos,
    ) -> hir::Expr {
        match lit {
            ast::Expression::NumericLiteral(n) => self.check_num_lit(n, false, ctx, pos),
            ast::Expression::StringLiteral(s) => {
                let value = s.value.to_string();
                // compiler.md §407 rule 2: a member literal converts to `A | null`.
                let alias = ctx.and_then(|ty| match self.apparent_type(ty) {
                    Type::StringAlias(id) => Some(id),
                    _ => self.nullable_alias_context(ty),
                });
                if let Some(id) = alias.as_ref() {
                    if let Some(discriminant) = self.string_aliases.get(id.0).and_then(|alias| {
                        alias
                            .members
                            .iter()
                            .position(|member| member == &value)
                            .and_then(|index| alias.member_discriminant(index))
                    }) {
                        return hir::Expr {
                            source_end: 0,
                            pending_work: None,
                            kind: ExprKind::Int(discriminant),
                            ty: Type::StringAlias(*id),
                            pos,
                        };
                    }
                }
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Str(value),
                    ty: Type::Str,
                    pos,
                }
            }
            ast::Expression::BooleanLiteral(b) => hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Bool(b.value),
                ty: Type::Bool,
                pos,
            },
            ast::Expression::NullLiteral(_) => self.null_literal(pos),
            ast::Expression::RegExpLiteral(regex) => {
                let pattern = regex.regex.pattern.text.to_string();
                let flags = regex_literal_flags(regex);
                if flags.contains('v') {
                    self.reject_subset(RejectionSite::RegexLiteralUnicodeSetsFlag, "the `v` flag requires ES2024 in a regex literal; use `new RegExp(pattern, \"v\")`", pos.clone());
                    return self.err_expr(pos);
                }
                if flags.contains('y') {
                    self.reject_subset(
                        RejectionSite::RegexSticky,
                        "`RegExp.lastIndex` is not in the language: sticky matching requires reading and writing that mutable state (Q31)",
                        pos.clone()
);
                    return self.err_expr(pos);
                }
                if let Err(error) = crate::regex::validate_literal(&pattern, &flags) {
                    self.reject_subset(
                        error.site,
                        format!("invalid regular-expression literal: {error}"),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let key = (pos.file.clone(), pos.line, pos.col);
                let name = if let Some(name) = self.regex_literals.get(&key) {
                    name.clone()
                } else {
                    let name = loop {
                        let name =
                            format!("__subscript_regex_literal_{}", self.next_regex_literal_id);
                        self.next_regex_literal_id += 1;
                        if !self.global_sigs.contains_key(&name) {
                            break name;
                        }
                    };
                    let init = hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Call {
                            reference_writes: Vec::new(),
                            box_fill: false,
                            callee: Callee::Regex(RegexFn::Literal),
                            args: vec![
                                hir::Expr {
                                    source_end: 0,
                                    pending_work: None,
                                    kind: ExprKind::Str(pattern),
                                    ty: Type::Str,
                                    pos: pos.clone(),
                                },
                                hir::Expr {
                                    source_end: 0,
                                    pending_work: None,
                                    kind: ExprKind::Str(flags),
                                    ty: Type::Str,
                                    pos: pos.clone(),
                                },
                            ],
                        },
                        ty: Type::RegExp,
                        pos: pos.clone(),
                    };
                    self.globals.push(hir::Global {
                        symbol: hir::Symbol::from_full_text(name.clone()),
                        name: name.clone(),
                        ty: Type::RegExp,
                        mutable: false,
                        init,
                        // compiler.md §137 rule 3b: regex globals precede all module work.
                        initializer_index: 0,
                        pos: pos.clone(),
                    });
                    self.regex_literals.insert(key, name.clone());
                    name
                };
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Global(hir::Symbol::from_full_text(name), false),
                    ty: Type::RegExp,
                    pos,
                }
            }
            other => {
                let p = self.pos(other.span());
                self.reject_subset(
                    RejectionSite::BigIntLiteral,
                    "literal form outside the decided surface",
                    p.clone(),
                );
                self.err_expr(p)
            }
        }
    }

    /// Contextual numeric literal typing (C4): integer literals adopt
    /// the sized type of their context and are range-checked; fractional
    /// literals adopt the contextual float type and are an error in an
    /// integer context. Context-free defaults: `i32` / `f64`.
    pub(super) fn check_num_lit(
        &mut self,
        n: &ast::NumericLiteral,
        negate: bool,
        ctx: Option<&Type>,
        pos: Pos,
    ) -> hir::Expr {
        let literal = PlacedNumber::of_literal(n, negate);
        let default = literal.default_type();
        self.number_at_place(literal, default, ctx, pos)
    }

    /// The type that a place gives a numeric literal (C4, §56.1). `default`
    /// is the type where the place gives no numeric type: `i32` or `f64`
    /// for a literal, and the declared type for a mirror constant
    /// (compiler.md §364 rule 4).
    pub(in crate::check) fn number_at_place(
        &mut self,
        literal: PlacedNumber,
        default: Type,
        ctx: Option<&Type>,
        pos: Pos,
    ) -> hir::Expr {
        let PlacedNumber {
            spelling: raw,
            value,
            fractional,
            exact,
        } = literal;
        let target = match ctx {
            Some(t)
                if self.instance_restriction(
                    crate::check::opaque::InstanceRestriction::SizedNumeric,
                    t,
                ) =>
            {
                Type::GenericNumber
            }
            Some(t) if self.apparent_type(t).is_numeric() => self.apparent_type(t),
            _ => default,
        };
        // §143: a numeric parameter context gives a literal no concrete storage width.
        if matches!(self.apparent_type(&target), Type::GenericNumber) {
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Float(value),
                ty: target,
                pos,
            };
        }
        if self.apparent_type(&target).is_float() {
            // Round-to-nearest-even first overflows binary16 at the
            // midpoint 65520: values below it still round to 65504.
            if self.apparent_type(&(target)) == Type::F16 && value.abs() >= 65_520.0 {
                self.reject_subset(
                    RejectionSite::HalfFloatLiteralRange,
                    format!("numeric literal {} out of range for `f16`", raw),
                    pos.clone(),
                );
                return self.err_expr(pos);
            }
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Float(value),
                ty: target,
                pos,
            };
        }
        if fractional {
            let name = self.type_name(&target);
            self.reject_subset(
                RejectionSite::FractionalIntegerLiteral,
                format!("fractional literal in integer context `{}`", name),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let integer = if let Some(exact) = exact {
            let (lo, hi) = self
                .apparent_type(&target)
                .int_bounds()
                .unwrap_or((i128::from(i64::MIN), i128::from(i64::MAX)));
            exact
                .filter(|value| *value >= lo && *value <= hi)
                .map(|value| value as i64)
        } else {
            // A synthesized node has no spelling, so the range check reads
            // its `f64` value (§56.1).
            let (lo, hi) = synthesized_int_range(&target).unwrap_or((i64::MIN, i64::MAX));
            (value >= lo as f64 && value <= hi as f64).then_some(value as i64)
        };
        let Some(integer) = integer else {
            let name = self.type_name(&target);
            self.reject_subset(
                RejectionSite::IntegerLiteralRange,
                format!("integer literal {} out of range for `{}`", raw, name),
                pos.clone(),
            );
            return self.err_expr(pos);
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Int(integer),
            ty: target,
            pos,
        }
    }

    pub(super) fn check_template(
        &mut self,
        tpl: &ast::TemplateLiteral,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let mut parts = Vec::new();
        for (i, quasi) in tpl.quasis.iter().enumerate() {
            let text = quasi
                .value
                .cooked
                .as_ref()
                .map(|c| c.to_string())
                .unwrap_or_else(|| quasi.value.raw.to_string());
            if !text.is_empty() {
                parts.push(TplPart::Text(text));
            }
            if let Some(e) = tpl.expressions.get(i) {
                self.permit_descriptor(e, crate::check::descriptor_read::Permit::Value);
                self.mark_typed_use(e, crate::check::staying::TypedUse::String);
                let mut checked = self.check_expr(e, None, fx);
                self.clear_typed_use(e);
                if matches!(self.apparent_type(&checked.ty), Type::Array(_)) {
                    checked = self.template_array_join(checked, e.span(), fx);
                }
                let printable = self.instance_restriction(
                    crate::check::opaque::InstanceRestriction::TemplateInterpolation,
                    &checked.ty,
                ) || self.apparent_type(&checked.ty).is_numeric()
                    || matches!(
                        self.apparent_type(&checked.ty),
                        Type::Str | Type::Bool | Type::Enum(_) | Type::StringAlias(_) | Type::Error
                    );
                if !printable && self.apparent_type(&checked.ty) == Type::Date {
                    // Q20: a Date has no implicit string form (the lib's
                    // would be local-time `toString`).
                    self.reject_api_form(
                        "Date",
                        "template interpolation",
                        "Date template interpolation",
                        checked.pos.clone(),
                    );
                } else if !printable {
                    let name = self.type_name(&checked.ty);
                    self.reject_subset(
                        RejectionSite::TemplateInterpolationKind,
                        format!(
                            "type `{}` cannot be interpolated into a template{}",
                            name,
                            self.null_test_fix_for_exprs(&[&checked])
                        ),
                        checked.pos.clone(),
                    );
                }
                parts.push(TplPart::Expr(checked));
            }
        }
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Template(parts),
            ty: Type::Str,
            pos,
        }
    }

    /// compiler.md §204 rule 2: an `Array` operand of a template is
    /// `operand.join(",")`. The checked operand is the receiver, so it
    /// evaluates once. A `FixedArray` operand is not in this rule.
    fn template_array_join(
        &mut self,
        operand: hir::Expr,
        span: oxc_span::Span,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        // `join` with no argument takes the separator ",".
        let builder = oxc_ast::builder::AstBuilder::new(self.prog.allocator);
        let call = ast::CallExpression::new(
            span,
            ast::Expression::new_identifier(span, "join", &builder),
            None,
            oxc_allocator::Vec::new_in(&self.prog.allocator),
            false,
            &builder,
        );
        let property = ast::IdentifierName::new(span, "join", &builder);
        let pos = operand.pos.clone();
        self.check_method_call_on(operand, &property, &call, fx, pos)
    }

    /// compiler.md §216 rule 1: the receiver of `join` on a string-literal
    /// alias element is `receiver.map((x) => `${x}`)`. The contextual
    /// parameter type carries the alias, so the alias needs no name in
    /// the scope of the call. The synthetic nodes take the span of the
    /// `join` call. No node of the callback is a call, so `active_call`
    /// and `operand_calls` do not read that span.
    pub(super) fn string_alias_elements(
        &mut self,
        receiver: hir::Expr,
        element: Type,
        span: oxc_span::Span,
        fx: &mut FnCtx<'p>,
        pos: &Pos,
    ) -> hir::Expr {
        let builder = oxc_ast::builder::AstBuilder::new(self.prog.allocator);
        let quasis = oxc_allocator::Vec::from_iter_in(
            [false, true].into_iter().map(|tail| {
                ast::TemplateElement::new(
                    span,
                    ast::TemplateElementValue {
                        raw: "".into(),
                        cooked: Some("".into()),
                    },
                    tail,
                    &builder,
                )
            }),
            &self.prog.allocator,
        );
        let expressions = oxc_allocator::Vec::from_iter_in(
            [ast::Expression::new_identifier(span, "__element", &builder)],
            &self.prog.allocator,
        );
        let text = ast::Expression::new_template_literal(span, quasis, expressions, &builder);
        let pattern = ast::BindingPattern::BindingIdentifier(ast::BindingIdentifier::boxed(
            span,
            "__element",
            &builder,
        ));
        let parameter = ast::FormalParameter::new(
            span,
            oxc_allocator::Vec::new_in(&self.prog.allocator),
            pattern,
            None,
            None,
            false,
            None,
            false,
            false,
            &builder,
        );
        let parameters = ast::FormalParameters::boxed(
            span,
            ast::FormalParameterKind::ArrowFormalParameters,
            oxc_allocator::Vec::from_iter_in([parameter], &self.prog.allocator),
            None,
            &builder,
        );
        let callback = ast::ArrowFunctionExpression::boxed(
            span,
            false,
            None,
            parameters,
            None,
            ast::ArrowFunctionBody::from(text),
            &builder,
        );
        let arguments = oxc_allocator::Vec::from_iter_in(
            [ast::Argument::ArrowFunctionExpression(callback)],
            &self.prog.allocator,
        );
        let call = ast::CallExpression::new(
            span,
            ast::Expression::new_identifier(span, "map", &builder),
            None,
            arguments,
            false,
            &builder,
        );
        self.check_array_method(
            receiver,
            element,
            (hir::ArrFn::Map, "map"),
            &call,
            fx,
            pos.clone(),
        )
    }

    /// The value of a module function or a static method (compiler.md
    /// §207.1 rule 1): a function pointer (C5). `direct_value` marks the
    /// whole initializer of a module variable.
    pub(super) fn module_function_value(
        &mut self,
        f: String,
        direct_value: bool,
        pos: Pos,
    ) -> hir::Expr {
        let value_decision = std::mem::replace(&mut self.function_value_decision, direct_value);
        self.decide_function_parameters(&f);
        self.function_value_decision = value_decision;
        let Some(sig) = self.fn_sigs.get(&f).cloned() else {
            return self.err_expr(pos);
        };
        if sig
            .params
            .iter()
            .any(|p| matches!(p.state, crate::check::initializer::TypeState::InProgress))
        {
            if direct_value {
                self.parameter_value_cycle(pos.clone());
            } else {
                self.cycle(pos.clone());
            }
            return self.err_expr(pos);
        }
        if sig.is_generator {
            self.reject_subset(
                RejectionSite::GeneratorFunctionValue,
                "generators may only be called, not passed as values",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        if let Some(parameter) = sig
            .params
            .iter()
            .find(|p| !p.optional && p.ty().absence() == Some(crate::types::Absence::Undefined))
        {
            self.reject_subset(RejectionSite::OptionalParameterFunctionValue,
                format!("`{f}` has parameter `{}` of type `T | undefined`, so it can only be called; pass a lambda that calls `{f}`", parameter.name), pos.clone());
            return self.err_expr(pos);
        }
        if self.undefined_result_value(&sig.ret, &pos) {
            return self.err_expr(pos);
        }
        // compiler.md §406 rule 8: a lambda that calls the function is the
        // accepted form of a value.
        if sig.params.iter().any(|parameter| parameter.optional) {
            self.reject_subset(
                RejectionSite::OptionalParameterFunctionValue,
                crate::check::optional_parameter::function_value_message(&hir::source_name(&f)),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let result = if sig.is_async {
            Type::AsyncHandle(Box::new(sig.ret))
        } else {
            sig.ret
        };
        let ty = Type::func(sig.params.iter().map(|p| p.ty().clone()).collect(), result);
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::FuncRef(hir::Symbol::from_full_text(f)),
            ty,
            pos,
        }
    }

    pub(super) fn check_ident(
        &mut self,
        id: &ast::IdentifierReference,
        ctx: Option<&Type>,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        let name = id.name.to_string();
        let pos = self.pos(id.span);
        // compiler.md §443.1a: parameter defaults follow declaration order.
        if fx.parameter_default
            && fx.scopes.last().is_some_and(|scope| {
                scope.parameter_names.contains(&name) && scope.pending.contains(&name)
            })
        {
            self.reject_subset(
                RejectionSite::LambdaDefaultParameterBeforeDeclaration,
                format!("parameter `{name}` is read before its declaration"),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        // §306: a completed local result can join a cycle when its caller is checked.
        if !self.result_dependencies.rejected.is_empty()
            && self
                .lambda_value_sources(
                    &ast::Expression::Identifier(oxc_allocator::Box::new_in(
                        id.clone_in(self.prog.allocator),
                        &self.prog.allocator,
                    )),
                    fx,
                )
                .into_iter()
                .flatten()
                .any(|(span, _)| self.result_dependencies.rejected.contains(&span))
        {
            return self.err_expr(pos);
        }
        if let Some(value) = self.check_group_value(&name, fx, &pos) {
            return value;
        }
        // compiler.md §253 rule 1: a binding named `undefined` is read as
        // a binding.
        if name == "undefined" && !self.binds_name(&name, fx) {
            self.reject_subset(
                if matches!(
                    ctx.map(|ty| self.apparent_type(ty)),
                    Some(Type::StringAlias(_))
                ) {
                    RejectionSite::UndefinedOptionalMember
                } else {
                    RejectionSite::UndefinedValue
                },
                crate::check::diagnostic_text::UNDEFINED_PLACES,
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        if let Some(scope) = fx.scopes.iter().rposition(|s| s.owns(&name)) {
            if fx.parameter_decisions.contains(&(scope, name.clone())) {
                self.cycle(pos.clone());
                return self.err_expr(pos);
            }
        }
        if let Some(local) = self.lookup_local(&name, &pos, fx) {
            if self.reject_caught_read(&name, &local, &pos, fx, false) {
                return self.err_expr(pos);
            }
            // §367 rule 2, §370 rule 4: a numeric literal `const` is the
            // literal of its value.
            if let Some(crate::check::mirror_constant::LiteralName::Const(number)) =
                self.literal_name_of(&name, fx)
            {
                if let Some(literal) = self.numeric_literal_reference(number, ctx, pos.clone()) {
                    return literal;
                }
            }
            let mut expr = hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Local(name, local.ty.clone(), local.annotated),
                ty: local.ty,
                pos,
            };
            self.apply_narrowing(&mut expr, fx);
            let typed_use = self.typed_use_at(id.span);
            expr.source_end = id.span.end;
            self.reject_null_fact_read(&expr, typed_use, fx);
            // compiler.md §406 rule 4: a read needs the presence fact.
            if self.optional_argument_read.take().as_deref() != Some(id.name.as_str())
                && self.reject_optional_parameter_read(
                    &expr,
                    fx,
                    matches!(typed_use, Some(super::super::staying::TypedUse::Member)),
                )
            {
                expr.ty = Type::Error;
            }
            return expr;
        }
        if matches!(
            self.type_scope_item(&name),
            Some(ScopeItem::Namespace {
                module: Some(_),
                ..
            })
        ) {
            let message = format!(
                "namespace import `{name}` is a static qualifier and cannot be used as a value"
            );
            if ctx.is_none() {
                self.reject_subset(RejectionSite::UnknownValueName, message, pos.clone());
            } else {
                self.reject_subset(
                    if matches!(
                        ctx.map(|ty| self.apparent_type(ty)),
                        Some(Type::Object | Type::Class(_) | Type::Error)
                            | Some(Type::Nullable(_, _))
                    ) {
                        RejectionSite::NamespaceContextValue
                    } else {
                        RejectionSite::NamespaceIncompatibleContext
                    },
                    message,
                    pos.clone(),
                );
            }
            return self.err_expr(pos);
        }
        let item = self.scope_item(&name, &pos, fx);
        match item {
            Some(ScopeItem::Poisoned | ScopeItem::Namespace { .. } | ScopeItem::Interface(_)) => {
                self.err_expr(pos)
            }
            Some(ScopeItem::Global(g)) => {
                // A mirror constant folds to its value (§364 rule 6).
                if let Some(constant) = self.ambient_int_consts.get(&g).cloned() {
                    return self.mirror_constant_reference(constant, ctx, pos);
                }
                // §367 rule 2, §370 rule 4: a numeric literal `const` is the
                // literal of its value, also through an import.
                if let Some(number) = self.global_numeric_literal(&g) {
                    if let Some(literal) = self.numeric_literal_reference(number, ctx, pos.clone())
                    {
                        return literal;
                    }
                }
                let shared = self.global_sigs.get(&g).is_none_or(|sig| sig.mutable);
                let ty = self.decide_global(&g, pos.clone());
                let mut expr = hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Global(hir::Symbol::from_full_text(g), shared),
                    ty,
                    pos,
                };
                self.apply_narrowing(&mut expr, fx);
                // compiler.md §378 rule 8: a read of a global.
                let typed_use = self.typed_use_at(id.span);
                expr.source_end = id.span.end;
                self.reject_null_fact_read(&expr, typed_use, fx);
                expr
            }
            Some(ScopeItem::Func(f)) => {
                let direct_value = self.initializer_root == Some(id.span);
                self.module_function_value(f, direct_value, pos)
            }
            Some(ScopeItem::GenericFunc(symbol)) => {
                let parameter = self.generic_fns.get(&symbol).and_then(|template| {
                    template
                        .function
                        .params
                        .items
                        .iter()
                        .find(|parameter| {
                            !parameter.optional
                                && parameter
                                    .type_annotation
                                    .as_ref()
                                    .is_some_and(|annotation| {
                                        super::super::annotation_positions::has_undefined(
                                            &annotation.type_annotation,
                                        )
                                    })
                        })
                        .map(|parameter| {
                            self.prog
                                .snippet(parameter.pattern.span())
                                .unwrap_or_default()
                                .to_owned()
                        })
                });
                if let Some(parameter) = parameter {
                    self.reject_subset(RejectionSite::OptionalParameterFunctionValue,
                        format!("`{name}` has parameter `{parameter}` of type `T | undefined`, so it can only be called; pass a lambda that calls `{name}`"), pos.clone());
                    return self.err_expr(pos);
                }

                self.reject_subset(
                    RejectionSite::GenericFunctionValue,
                    format!(
                        "generic function `{}` has no first-class value; call it directly or use a lambda",
                        name
                    ),
                    pos.clone(),
                );
                self.err_expr(pos)
            }
            Some(ScopeItem::Class(_)) | Some(ScopeItem::GenericClass(_)) => {
                self.reject_subset(
                    RejectionSite::ClassRuntimeValue,
                    format!("class `{}` used as a value", name),
                    pos.clone(),
                );
                self.err_expr(pos)
            }
            Some(ScopeItem::Enum(_)) => {
                self.reject_subset(
                    RejectionSite::EnumObjectValue,
                    format!("enum `{}` used as a value; use a member", name),
                    pos.clone(),
                );
                self.err_expr(pos)
            }
            Some(ScopeItem::TypeAlias(_) | ScopeItem::SourceAlias(_)) => {
                self.reject_subset(
                    RejectionSite::MirrorTypeAliasValue,
                    format!("type alias `{name}` used as a value"),
                    pos.clone(),
                );
                self.err_expr(pos)
            }
            Some(ScopeItem::StringAlias(_)) => {
                self.reject_subset(
                    RejectionSite::LiteralAliasValue,
                    format!("string-literal union alias `{name}` used as a value"),
                    pos.clone(),
                );
                self.err_expr(pos)
            }
            Some(ScopeItem::StandardFile(_)) => {
                self.reject_subset(
                    RejectionSite::FileModuleFunctionValue,
                    format!(
                        "`{name}` from node:fs/promises can only be called; {}",
                        crate::check::file_module::FORMS
                    ),
                    pos.clone(),
                );
                self.err_expr(pos)
            }
            Some(ScopeItem::StandardText(_)) => self.reject_text_function_value(&name, pos),
            Some(ScopeItem::Foreign(_)) => {
                self.reject_subset(
                    RejectionSite::ForeignFunctionValue,
                    format!("foreign function `{}` may only be called", name),
                    pos.clone(),
                );
                self.err_expr(pos)
            }
            None => {
                if name == "NaN" || name == "Infinity" {
                    // Local and program declarations shadow ambient constants.
                    hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Float(if name == "NaN" {
                            f64::NAN
                        } else {
                            f64::INFINITY
                        }),
                        ty: Type::F64,
                        pos,
                    }
                } else if name == "eval" || name == "Function" {
                    self.reject_subset(
                        RejectionSite::DynamicEvaluatorValue,
                        "no dynamic code evaluation",
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else if name == "Context" {
                    self.reject_subset(
                        RejectionSite::ContextValue,
                        "`Context` is an ambient namespace, not a value; use \
                         `Context.collect()`, `Context.free(value)`, or await \
                         `Context.suspend()` (Q6/Q7/Q34)",
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else if name == "Array" {
                    // compiler.md §105.1 rule 1: the builtin namespace
                    // resolves like any other name, and a namespace is
                    // not a value.
                    self.reject_api_form(
                        "Array",
                        "Array used as a value",
                        "Array used as a value",
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else if name == "Math" {
                    // The ambient namespace is not a value (Q19): it
                    // cannot be assigned, passed, or stored.
                    self.reject_api_form(
                        "Math",
                        "Math used as a value",
                        "Math used as a value",
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else if name == "Number" {
                    self.reject_subset(
                        RejectionSite::NumberValue,
                        "`Number` is an ambient namespace, not a value or coercion; \
                         use `Number.<member>` (Q25)",
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else if name == "JSON" {
                    self.reject_subset(
                        RejectionSite::JsonValue,
                        "`JSON` is an ambient namespace, not a value; use \
                         `JSON.stringify(value)` or `JSON.parse<T>(text)` (Q28)",
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else if name == "Date" {
                    // The ambient Date surface is a type and a namespace,
                    // never a value (Q20).
                    self.reject_subset(
                        RejectionSite::DateValue,
                        "`Date` is not a value; only `new Date(ms)`, `Date.UTC(…)`, \
                         and `Date.now()` are accepted (Q20)",
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else if name == "Map" || name == "Set" {
                    self.reject_subset(
                        RejectionSite::MapSetValue,
                        format!(
                            "`{name}` is a generic reference class, not a value; \
                             construct it with explicit type arguments (Q24)"
                        ),
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else if crate::ambient::ambient_fn(&name).is_some() {
                    self.reject_subset(
                        RejectionSite::AmbientFunctionValue,
                        format!("ambient function `{}` may only be called", name),
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else if crate::ambient::number_global(&name).is_some()
                    || name == "isNaN"
                    || name == "isFinite"
                {
                    self.reject_subset(
                        RejectionSite::NumberGlobalValue,
                        format!("`{name}` may only be called, not read as a value (Q25)"),
                        pos.clone(),
                    );
                    self.err_expr(pos)
                } else {
                    self.reject_subset(
                        if name == "Object" {
                            RejectionSite::ObjectReflectionValue
                        } else if crate::ambient::lib_value_name(&name) {
                            RejectionSite::UnknownAmbientValueName
                        } else {
                            RejectionSite::UnboundValueName
                        },
                        if name == "Object" {
                            "`Object` reflection is not supported; read known fields explicitly"
                                .to_owned()
                        } else {
                            format!("unknown name `{}`", name)
                        },
                        pos.clone(),
                    );
                    self.err_expr(pos)
                }
            }
        }
    }

    /// Rewrites a nullable expression to its narrowed type when its
    /// path is in the current non-null set (C7).
    pub(super) fn apply_narrowing(&self, e: &mut hir::Expr, fx: &FnCtx<'p>) {
        if matches!(self.apparent_type(&e.ty), Type::Nullable(_, _)) {
            if let Some(key) = path_key(e) {
                if fx
                    .narrowed
                    .get(&key)
                    .is_some_and(|fact| fact.narrows_type())
                {
                    e.ty = self.non_null_type(&e.ty);
                }
            }
        }
    }
}

// A string sum splices its operands without changing interpolation expressions.
impl Checker<'_> {
    pub(super) fn append_string_parts(&self, parts: &mut Vec<TplPart>, mut operand: hir::Expr) {
        let incoming = match operand.kind {
            ExprKind::Template(parts) => parts,
            ExprKind::Str(text) => vec![TplPart::Text(text)],
            ExprKind::Cast(inner) => {
                if self.apparent_type(&operand.ty) == Type::Str
                    && matches!(self.apparent_type(&inner.ty), Type::StringAlias(_))
                {
                    vec![TplPart::Expr(*inner)]
                } else {
                    operand.kind = ExprKind::Cast(inner);
                    vec![TplPart::Expr(operand)]
                }
            }
            _ => vec![TplPart::Expr(operand)],
        };
        for part in incoming {
            match (parts.last_mut(), part) {
                (Some(TplPart::Text(previous)), TplPart::Text(text)) => previous.push_str(&text),
                (_, part) => parts.push(part),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::literal_default_type;
    use crate::types::Type;
    use oxc_ast::ast;

    fn default_of(source: &str) -> Option<Type> {
        let allocator = oxc_allocator::Allocator::default();
        let program = crate::parse::parse_program(
            &allocator,
            &[crate::SourceFile::entry(
                "main.ts",
                &format!("const x = {source};"),
            )],
        )
        .expect("parse");
        let ast::Statement::VariableDeclaration(var) = &program.files[0].module.body[0] else {
            panic!("the item must be a declaration");
        };
        literal_default_type(var.declarations[0].init.as_ref().expect("initializer"))
    }

    // Cost: less than 0.01 s in debug; no code generation.
    #[test]
    fn regex_flags_keep_source_order() {
        let allocator = oxc_allocator::Allocator::default();
        let program = crate::parse::parse_program(
            &allocator,
            &[crate::SourceFile::entry(
                "main.ts",
                "const a = /a/ig; const b = /a/gi;",
            )],
        )
        .expect("parse");
        let flags: Vec<_> = program.files[0]
            .module
            .body
            .iter()
            .map(|statement| {
                let ast::Statement::VariableDeclaration(declaration) = statement else {
                    panic!("variable");
                };
                let Some(ast::Expression::RegExpLiteral(regex)) = &declaration.declarations[0].init
                else {
                    panic!("regex");
                };
                super::regex_literal_flags(regex)
            })
            .collect();
        assert_eq!(flags, ["ig", "gi"]);
    }

    #[test]
    fn literal_default_type_gives_the_c4_type_of_each_literal_kind() {
        for (source, expected) in [
            ("1", Some(Type::I32)),
            ("0x10", Some(Type::I32)),
            ("-3", Some(Type::I32)),
            ("(7)", Some(Type::I32)),
            ("2.5", Some(Type::F64)),
            ("1e3", Some(Type::F64)),
            ("-(1.5)", Some(Type::F64)),
            ("\"s\"", Some(Type::Str)),
            ("true", Some(Type::Bool)),
            ("false", Some(Type::Bool)),
            ("1 + 1", None),
            ("`s`", None),
            ("-x", None),
        ] {
            assert_eq!(default_of(source), expected, "{source}");
        }
    }
}

#[cfg(test)]
#[path = "erasure_tests.rs"]
mod erasure_tests;
