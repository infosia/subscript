//! The alias-to-string decision for value places (§259) and operands (§299).

use oxc_span::GetSpan;

use super::rejection::RejectionSite;
use super::type_rules::cast_value;
use super::{Checker, FnCtx};
use crate::{hir, Type};
use oxc_ast::ast::{self as ast, BinaryOperator as BinaryOp};
use std::collections::HashSet;

pub(super) enum StringOperand<'a> {
    Place(&'a Type),
    Binary {
        op: BinaryOp,
        other: &'a mut hir::Expr,
        literal: Option<&'a str>,
        compound: bool,
        left: bool,
    },
    Member,
    Assertion(&'a Type),
    Case {
        subject: &'a mut hir::Expr,
        literal: Option<&'a str>,
    },
}

impl<'p> Checker<'p> {
    /// Every site reads this decision before constructing the §259 conversion.
    pub(super) fn convert_string_operand(
        &mut self,
        value: &mut hir::Expr,
        usage: StringOperand<'_>,
    ) -> bool {
        // §299 rules 2 and 2a: literal operands take check_lit's existing
        // member decision. A non-member remains a string literal and keeps
        // the existing operator/case diagnostic instead of widening the alias.
        let literal_other = match usage {
            StringOperand::Binary {
                op:
                    BinaryOp::Equality
                    | BinaryOp::Inequality
                    | BinaryOp::StrictEquality
                    | BinaryOp::StrictInequality,
                ref other,
                literal: Some(text),
                compound: false,
                ..
            } => (self.apparent_type(&other.ty) == Type::Str).then_some(text),
            StringOperand::Case {
                ref subject,
                literal: Some(text),
            } => (self.apparent_type(&subject.ty) == Type::Str).then_some(text),
            _ => None,
        };
        let literal_other = literal_other.filter(|_| {
            matches!(self.apparent_type(&value.ty), Type::StringAlias(_))
                || self.nullable_alias_context(&value.ty).is_some()
        });
        if let Some(text) = literal_other {
            let case = matches!(usage, StringOperand::Case { .. });
            let other = match usage {
                StringOperand::Binary { other, .. } => other,
                StringOperand::Case { subject, .. } => subject,
                _ => return false,
            };
            let original_field =
                matches!(other.kind, hir::ExprKind::Field { .. }).then(|| other.clone());
            *other = self.check_lit(
                &ast::Expression::new_string_literal(
                    oxc_span::Span::default(),
                    text,
                    None,
                    &oxc_ast::builder::AstBuilder::new(self.prog.allocator),
                ),
                Some(&value.ty),
                other.pos.clone(),
            );
            if case && self.apparent_type(&other.ty) == Type::Str {
                let alias_name = self.type_name(&value.ty);
                self.reject_subset(RejectionSite::LiteralAliasUnknownCase,
                    format!("case label {text:?} is not a member of string-literal union alias `{alias_name}`"), other.pos.clone());
                *value = self.err_expr(value.pos.clone());
            }
            if let Some(original) =
                original_field.filter(|_| self.apparent_type(&other.ty) != Type::Str)
            {
                // §316: retain receiver evaluation when the literal supplies the discriminant.
                other.kind = hir::ExprKind::Seq {
                    effects: vec![original],
                    value: Box::new(other.clone()),
                };
            }
            return false;
        }
        // §437 rules 3 and 4: nullable aliases retain their absence.
        if self.nullable_alias_context(&value.ty).is_some()
            && self.apparent_type(&value.ty).absence() == Some(crate::types::Absence::Null)
        {
            if let StringOperand::Binary { other, literal, .. } = &usage {
                if literal.is_some() || matches!(other.kind, hir::ExprKind::Str(_)) {
                    return false;
                }
            }
            let nullable_string = |ty: &Type| {
                matches!(self.apparent_type(ty),
                Type::Nullable(ref inner, crate::types::Absence::Null) if self.apparent_type(inner) == Type::Str)
            };
            let converts = match &usage {
                StringOperand::Place(target) => nullable_string(target),
                StringOperand::Binary {
                    op:
                        BinaryOp::Equality
                        | BinaryOp::Inequality
                        | BinaryOp::StrictEquality
                        | BinaryOp::StrictInequality,
                    other,
                    literal: None,
                    compound: false,
                    ..
                } => self.apparent_type(&other.ty) == Type::Str || nullable_string(&other.ty),
                _ => false,
            };
            if converts {
                *value = cast_value(value.clone(), Type::nullable(Type::Str));
            }
            return converts;
        }
        let Type::StringAlias(alias) = self.apparent_type(&value.ty) else {
            return false;
        };
        let string = |ty: &Type| {
            let apparent = self.apparent_type(ty);
            apparent == Type::Str
                || matches!(apparent, Type::Nullable(ref inner, _) if self.apparent_type(inner) == Type::Str)
        };
        let converts = match usage {
            StringOperand::Place(target) => string(target),
            StringOperand::Member => true,
            StringOperand::Assertion(target) => self.apparent_type(target) == Type::Str,
            StringOperand::Case { subject, .. } => self.apparent_type(&subject.ty) == Type::Str,
            StringOperand::Binary {
                op,
                other,
                compound,
                left,
                ..
            } => {
                let literal = matches!(&other.kind, hir::ExprKind::Str(_));
                let other = self.apparent_type(&other.ty);
                match op {
                    BinaryOp::Addition if compound => !left && other == Type::Str,
                    BinaryOp::Addition => other == Type::Str || other == Type::StringAlias(alias),
                    BinaryOp::Equality
                    | BinaryOp::Inequality
                    | BinaryOp::StrictEquality
                    | BinaryOp::StrictInequality
                        if !compound && !literal =>
                    {
                        string(&other)
                    }
                    _ => false,
                }
            }
        };
        if converts {
            *value = cast_value(value.clone(), Type::Str);
        }
        converts
    }

    /// §437 rule 2: a value join converts both operands before it returns the type.
    pub(super) fn join_value_operands(
        &mut self,
        left: &mut hir::Expr,
        right: &mut hir::Expr,
    ) -> Option<Type> {
        let ty = self.conditional_join(&left.ty, &right.ty)?;
        self.convert_string_operand(left, StringOperand::Place(&ty));
        self.convert_string_operand(right, StringOperand::Place(&ty));
        Some(ty)
    }

    /// §299 rules 1.6 and 4: any string widens a context-free alias list.
    pub(super) fn string_alias_array_element(
        &mut self,
        previous: &mut [hir::Expr],
        next: &mut hir::Expr,
        element: &Type,
    ) -> Option<Type> {
        let join = self.conditional_join(element, &next.ty)?;
        let alias = |ty: &Type| {
            matches!(self.apparent_type(ty), Type::StringAlias(_))
                || self.nullable_alias_context(ty).is_some()
        };
        if (self.apparent_type(&join) == Type::Str
            || self.apparent_type(&join) == Type::nullable(Type::Str))
            && (alias(element) || alias(&next.ty))
        {
            for value in previous {
                self.convert_string_operand(value, StringOperand::Place(&join));
            }
            self.convert_string_operand(next, StringOperand::Place(&join));
            return Some(join);
        }
        None
    }

    pub(super) fn checked_string_literal_operand(
        &self,
        source: &ast::Expression,
        checked: &hir::Expr,
        fx: &FnCtx<'p>,
    ) -> Option<String> {
        self.checked_literal_operand(source, checked, fx)
            .and_then(|literal| literal.as_string().map(str::to_owned))
    }

    pub(super) fn check_switch_case_test(
        &mut self,
        t: &ast::Expression,
        subject: (
            &hir::Expr,
            Option<&super::literal_operand::LiteralOperand>,
            bool,
        ),
        alias_switch: Option<&(String, Vec<String>)>,
        alias_members_seen: &mut HashSet<usize>,
        alias_labels_valid: &mut bool,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        let (disc, subject_literal, prior_test) = subject;
        let mut subject_value = disc.clone();
        let disc = &mut subject_value;
        self.mark_operand_calls(t);
        let undefined = self.is_undefined_token(t, fx);
        let absence_label = undefined
            || matches!(
                super::expr::unparen_expr(t),
                ast::Expression::NullLiteral(_)
            );
        let apparent = self.apparent_type(&disc.ty);
        if absence_label && apparent.nullable_switch_discriminant().is_some() {
            let needs_undefined = apparent.absence() == Some(crate::types::Absence::Undefined);
            if undefined != needs_undefined {
                let label = if needs_undefined { "undefined" } else { "null" };
                self.reject_with_example(
                    RejectionSite::NullableSwitchLabel,
                    format!(
                        "the label `{}` never equals a `{}` value; write `case {label}`",
                        if undefined { "undefined" } else { "null" },
                        self.type_name(&disc.ty)
                    ),
                    self.pos(t.span()),
                    if needs_undefined {
                        &super::rejection::emission::SWITCH_UNDEFINED_LABEL
                    } else {
                        &super::rejection::emission::SWITCH_NULL_LABEL
                    },
                );
            }
        }
        let mut checked = if undefined {
            self.null_literal(self.pos(t.span()))
        } else {
            self.check_expr(t, Some(&disc.ty), fx)
        };
        let label = if undefined { "undefined" } else { "null" };
        if self.apparent_type(&checked.ty) == Type::Null
            && matches!(checked.kind, hir::ExprKind::Null)
        {
            if self
                .apparent_type(&disc.ty)
                .nullable_switch_discriminant()
                .is_none()
            {
                if self.involves_type_parameter(&disc.ty) {
                    self.reject_subset(RejectionSite::SwitchDiscriminantKind,
                        format!("case {label} needs a concrete nullable string or alias discriminant; type parameter in `{}` has no instance label representation", self.type_name(&disc.ty)), checked.pos.clone());
                } else if self.apparent_type(&disc.ty).is_integer()
                    || matches!(
                        self.apparent_type(&disc.ty),
                        Type::Enum(_) | Type::Str | Type::StringAlias(_)
                    )
                {
                    let message = format!(
                        "case {label} is not defined for `{}`; only a nullable type has {} {label} value",
                        self.type_name(&disc.ty),
                        if undefined { "an" } else { "a" }
                    );
                    if undefined {
                        self.reject_with_example(
                            RejectionSite::NonNullableNullEquality,
                            message,
                            checked.pos.clone(),
                            &super::rejection::emission::SWITCH_NONNULL_UNDEFINED,
                        );
                    } else {
                        self.reject_subset(
                            RejectionSite::NonNullableNullEquality,
                            message,
                            checked.pos.clone(),
                        );
                    }
                }
            }
            return checked;
        }
        let apparent = self.apparent_type(&disc.ty);
        if let Some(inner) = apparent.nullable_switch_discriminant() {
            if matches!(self.apparent_type(&checked.ty), Type::Nullable(_, _)) {
                let absence = if self.apparent_type(&checked.ty).absence()
                    == Some(crate::types::Absence::Undefined)
                {
                    "undefined"
                } else {
                    "null"
                };
                self.reject_subset(RejectionSite::NullableSwitchLabel,
                    format!("case label has nullable type `{}`; test the label value with `!== {absence}` first, or use `case {}`", self.type_name(&checked.ty), if apparent.absence() == Some(crate::types::Absence::Undefined) { "undefined" } else { "null" }), checked.pos.clone());
                return self.err_expr(checked.pos.clone());
            }
            disc.ty = inner.clone();
        }
        let label_operand = self.checked_literal_operand(t, &checked, fx);
        self.check_literal_case(
            disc,
            (subject_literal, label_operand.as_ref()),
            prior_test,
            t,
            fx,
        );
        let subject_literal = subject_literal.and_then(|literal| literal.as_string());
        let label_literal = label_operand
            .as_ref()
            .and_then(|literal| literal.as_string())
            .map(str::to_owned);
        self.convert_string_operand(
            disc,
            StringOperand::Binary {
                op: BinaryOp::StrictEquality,
                other: &mut checked,
                literal: label_literal.as_deref(),
                compound: false,
                left: true,
            },
        );
        self.convert_string_operand(
            &mut checked,
            StringOperand::Case {
                subject: disc,
                literal: subject_literal,
            },
        );
        let disc_ty = &disc.ty;
        let string_subject = self.apparent_type(disc_ty) == Type::Str;
        if let Some((alias_name, members)) = alias_switch {
            match label_literal {
                Some(label) => {
                    if let Some(index) = members.iter().position(|member| member == &label) {
                        self.require_expr_assignable(&mut checked, disc_ty, fx, "the case label");
                        if !alias_members_seen.insert(index) {
                            *alias_labels_valid = false;
                            self.reject_subset(RejectionSite::LiteralAliasDuplicateCase, format!(
                                    "duplicate case label {label:?} for string-literal union alias `{alias_name}`"
                                ), checked.pos.clone());
                        }
                    } else {
                        *alias_labels_valid = false;
                        self.reject_subset(RejectionSite::LiteralAliasUnknownCase, format!(
                                "case label {label:?} is not a member of string-literal union alias `{alias_name}`"
                            ), checked.pos.clone());
                    }
                }
                _ if string_subject => {}
                _ => {
                    *alias_labels_valid = false;
                    self.reject_subset(RejectionSite::AliasCaseNonLiteral, format!(
                            "case labels for string-literal union alias `{alias_name}` must be string literals naming a member"
                        ), checked.pos.clone());
                }
            }
        } else if (self.involves_type_parameter(disc_ty)
            || self.involves_type_parameter(&checked.ty))
            && self.generic_overlap(disc_ty, &checked.ty)
        {
            // §143 rule 1a: case labels compare values, rather than assign them.
        } else {
            self.require_expr_assignable(&mut checked, disc_ty, fx, "the case label");
        }
        checked
    }

    /// §321: save the subject once and compare each label in source order.
    pub(super) fn finish_alias_string_switch(
        &mut self,
        disc: &mut hir::Expr,
        cases: &mut [hir::SwitchCase],
        out: &mut Vec<hir::Stmt>,
    ) {
        if !matches!(self.apparent_type(&disc.ty), Type::StringAlias(_))
            || !cases.iter().filter_map(|c| c.test.as_ref()).any(|test| {
                let ty = self.apparent_type(&test.ty);
                ty == Type::Str
                    || matches!(ty, Type::Nullable(ref inner, _) if self.apparent_type(inner) == Type::Str)
            })
        {
            return;
        }
        let name = format!("#switch:{}:{}", disc.pos.line, disc.pos.col);
        out.push(hir::Stmt::Let {
            name: name.clone(),
            ty: disc.ty.clone(),
            mutable: false,
            dispose: false,
            init: disc.clone(),
            pos: disc.pos.clone(),
        });
        for case in cases {
            if let Some(test) = case.test.take() {
                let mut subject = hir::Expr {
                    kind: hir::ExprKind::Local(name.clone(), disc.ty.clone(), false),
                    ..disc.clone()
                };
                let mut other = test.clone();
                self.convert_string_operand(
                    &mut subject,
                    StringOperand::Binary {
                        op: BinaryOp::StrictEquality,
                        other: &mut other,
                        literal: None,
                        compound: false,
                        left: true,
                    },
                );
                case.test = Some(hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: hir::ExprKind::Binary {
                        op: if Type::compares_string_content(
                            &self.apparent_type(&subject.ty),
                            &self.apparent_type(&test.ty),
                        ) {
                            hir::BinOp::StrEq
                        } else {
                            hir::BinOp::Eq
                        },
                        left: Box::new(subject),
                        right: Box::new(test),
                    },
                    ty: Type::Bool,
                    pos: case.pos.clone(),
                });
            }
        }
        *disc = hir::Expr {
            kind: hir::ExprKind::Bool(true),
            ty: Type::Bool,
            ..disc.clone()
        };
    }

    /// §299 rule 2: a literal subject can meet alias and string labels in
    /// one switch. A boolean dispatch preserves label evaluation order,
    /// fallthrough, and the no-match exit while each pair keeps its compare.
    pub(super) fn finish_literal_string_switch(
        &mut self,
        disc: &mut hir::Expr,
        cases: &mut [hir::SwitchCase],
        literal: Option<&str>,
    ) {
        let Some(text) = literal else {
            return;
        };
        if self.apparent_type(&disc.ty) != Type::Str
            || !cases
                .iter()
                .filter_map(|case| case.test.as_ref())
                .any(|test| matches!(self.apparent_type(&test.ty), Type::StringAlias(_)))
        {
            return;
        }
        for case in cases {
            if let Some(test) = case.test.take() {
                let mut test = test;
                let mut subject = disc.clone();
                self.convert_string_operand(
                    &mut test,
                    StringOperand::Binary {
                        op: BinaryOp::StrictEquality,
                        other: &mut subject,
                        literal: Some(text),
                        compound: false,
                        left: false,
                    },
                );
                case.test = Some(hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: hir::ExprKind::Binary {
                        op: hir::BinOp::Eq,
                        left: Box::new(subject),
                        right: Box::new(test),
                    },
                    ty: Type::Bool,
                    pos: case.pos.clone(),
                });
            }
        }
        *disc = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::Bool(true),
            ty: Type::Bool,
            pos: disc.pos.clone(),
        };
    }
}

/// §428 rule 5: unknown kinds conservatively end the clause fact.
pub(super) fn label_ends_switch_fact(value: &hir::Expr) -> bool {
    use hir::ExprKind as K;
    if !matches!(
        value.kind,
        K::Int(_)
            | K::Float(_)
            | K::Bool(_)
            | K::Str(_)
            | K::Null
            | K::This
            | K::Local(..)
            | K::Global(..)
            | K::FuncRef(_)
            | K::EnumMember { .. }
            | K::Unary { .. }
            | K::Binary { .. }
            | K::AbsenceTest { .. }
            | K::Cast(_)
            | K::Field { .. }
            | K::Length(_)
            | K::Index { .. }
            | K::Cond { .. }
            | K::Prefix { .. }
            | K::Seq { .. }
            | K::Template(_)
    ) {
        return true;
    }
    value.children().into_iter().any(|child| match child {
        hir::HirChild::Expr(expr) => label_ends_switch_fact(expr),
        _ => true,
    })
}
