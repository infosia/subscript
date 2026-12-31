//! Checks the conditional expression (compiler.md §146, §195.1, §242
//! rule 1a, §248 rule 2, §249 rule 1, §258 rule 3, §300).

use crate::check::narrowing_fact::FactSet;
use crate::check::rejection::RejectionSite;
use oxc_ast::ast;
use oxc_span::GetSpan;
use std::collections::HashSet;

use crate::check::{Checker, FnCtx};
use crate::diag::Pos;
use crate::hir::{self, ExprKind};
use crate::types::Type;

impl<'p> Checker<'p> {
    /// §450: place the token using the peer's absence spelling. The HIR
    /// literal and the value joins are shared with null (§195.7).
    pub(in crate::check) fn undefined_value_at(
        &mut self,
        expression: &ast::Expression<'_>,
        peer: &Type,
        join: bool,
        fx: &FnCtx<'p>,
    ) -> Option<hir::Expr> {
        if !self.is_undefined_token(expression, fx) {
            return None;
        }
        let pos = self.pos(expression.span());
        let ty = peer.clone();
        if ty == Type::Error {
            return Some(self.err_expr(pos));
        }
        if ty.absence() == Some(crate::types::Absence::Undefined)
            || (join && ty.absence().is_none() && self.allows_nullable(&ty))
        {
            return Some(self.null_literal(pos));
        }
        if join && (ty.absence() == Some(crate::types::Absence::Null) || ty == Type::Null) {
            self.reject_both_spellings(pos.clone());
        } else if join {
            self.reject_subset(
                RejectionSite::ConditionalJoinGeneralUnionAndUndefined,
                format!(
                    "conditional branches have no common type: `undefined` and `{}`",
                    self.type_name(peer)
                ),
                pos.clone(),
            );
        } else {
            self.reject_subset(
                RejectionSite::AssignmentTypeMismatch,
                format!(
                    "the assignment expects `{}`, got `undefined`",
                    self.type_name(peer)
                ),
                pos.clone(),
            );
        }
        Some(self.err_expr(pos))
    }

    // C4 and Q32: a literal can adopt a numeric or string-alias context.
    // compiler.md §407 rule 4: `A | null` gives a member literal the alias.
    pub(super) fn literal_context(&self, ty: &Type) -> Option<Type> {
        if let Some(alias) = self.nullable_alias_context(ty) {
            return Some(Type::StringAlias(alias));
        }
        (self.apparent_type(ty).is_numeric()
            || matches!(self.apparent_type(ty), Type::StringAlias(_)))
        .then(|| ty.clone())
    }

    /// The alias `A` of a context `A | null` (compiler.md §407 rule 2).
    pub(in crate::check) fn nullable_alias_context(
        &self,
        ty: &Type,
    ) -> Option<crate::types::StringAliasId> {
        let Type::Nullable(inner, _) = self.apparent_type(ty) else {
            return None;
        };
        match self.apparent_type(&inner) {
            Type::StringAlias(alias) => Some(alias),
            _ => None,
        }
    }

    /// Whether one operand has the `null` spelling and the other has the
    /// `undefined` spelling (compiler.md §195.1 rule 3). An operand has the
    /// `null` spelling if it is the `null` literal or a `T | null` value. A
    /// generic union has the spelling of each member (§195.11 rule 5).
    pub(super) fn joins_null_and_undefined(&self, left: &Type, right: &Type) -> bool {
        let spelled = |ty: &Type, absence: crate::types::Absence| {
            let types = match self.apparent_type(ty) {
                Type::GenericUnion(types) => types.into_vec(),
                other => vec![other],
            };
            types.iter().any(|member| {
                member.absence() == Some(absence)
                    || (*member == Type::Null && absence == crate::types::Absence::Null)
            })
        };
        let (null, undefined) = (
            crate::types::Absence::Null,
            crate::types::Absence::Undefined,
        );
        (spelled(left, null) && spelled(right, undefined))
            || (spelled(right, null) && spelled(left, undefined))
    }

    /// Reports the S011 of a join that holds both absence spellings
    /// (compiler.md §195.1 rule 3).
    pub(super) fn reject_both_spellings(&mut self, pos: Pos) {
        self.reject_subset(
            RejectionSite::UndefinedNullUnion,
            "`T | null | undefined` has no representation; a nullable type has one absence spelling, `null` or `undefined`",
            pos,
        );
    }

    /// §437 rule 2: aliases and strings share the value join.
    // §146: equal types and legal nullable pairs have a symmetric join.
    // §195.1 rule 2: the `null` literal joins the `null` spelling only.
    pub(in crate::check) fn conditional_join(&self, left: &Type, right: &Type) -> Option<Type> {
        if matches!(left, Type::Error) || matches!(right, Type::Error) {
            return Some(Type::Error);
        }
        if left == right {
            return Some(left.clone());
        }
        for (value, other) in [(left, right), (right, left)] {
            let base = |ty: &Type| match self.apparent_type(ty) {
                Type::Nullable(inner, crate::types::Absence::Null) => self.apparent_type(&inner),
                ty => ty,
            };
            if matches!(base(value), Type::StringAlias(_)) && base(other) == Type::Str {
                return Some(if value.absence().is_some() || other.absence().is_some() {
                    Type::nullable(Type::Str)
                } else {
                    Type::Str
                });
            }
            if let Type::Nullable(inner, spelling) = value {
                if (other == inner.as_ref()
                    || (matches!(other, Type::Null) && *spelling == crate::types::Absence::Null))
                    && self.allows_nullable(inner)
                {
                    return Some(value.clone());
                }
            }
            if matches!(other, Type::Null)
                && value.absence().is_none()
                && self.allows_nullable(value)
            {
                return Some(Type::nullable(value.clone()));
            }
        }
        None
    }

    // compiler.md §402 rule 2: a null peer cannot discard the never fact.
    pub(super) fn reject_never_null_join(
        &mut self,
        left: &hir::Expr,
        right: &hir::Expr,
        fx: &FnCtx<'p>,
    ) {
        for (value, peer) in [(left, right), (right, left)] {
            if self.apparent_type(&peer.ty) != Type::Null {
                continue;
            }
            if let Some(line) = fx.never_values.get(&value.never_key()).copied() {
                self.reject_subset(
                    RejectionSite::NullFactRead,
                    if self.apparent_type(&value.ty).absence()
                        == Some(crate::types::Absence::Undefined)
                    {
                        crate::check::staying::undefined_fact_message(
                            &crate::check::staying::place_name(value),
                            line,
                        )
                    } else {
                        crate::check::staying::null_fact_message(
                            &crate::check::staying::place_name(value),
                            line,
                        )
                    },
                    value.pos.clone(),
                );
            }
        }
    }

    pub(super) fn check_cond(
        &mut self,
        c: &ast::ConditionalExpression,
        (ctx, kind): (Option<&Type>, super::entry::ContextKind),
        list_candidate: bool,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let leaves = self.callback_leaf_place.take();
        let void_leaves = self.void_leaf_place.take();
        let cond = self.check_truth_expr(&c.test, fx);
        if !self.instance_restriction(
            crate::check::opaque::InstanceRestriction::BooleanContext,
            &cond.ty,
        ) && !matches!(self.apparent_type(&cond.ty), Type::Bool | Type::Error)
        {
            let name = self.type_name(&cond.ty);
            self.reject_truth_test(
                if matches!(
                    self.apparent_type(&cond.ty),
                    Type::AsyncHandle(_) | Type::Func(_)
                ) {
                    RejectionSite::ConditionalAlwaysTruthyCondition
                } else {
                    RejectionSite::ConditionalNonBooleanCondition
                },
                format!("condition must be boolean, got `{}`", name),
                cond.pos.clone(),
                &cond.ty,
            );
        }
        let mut note_paths = fx.narrowing_note_paths();
        let (then_extra, else_extra) = self.narrowing_paths(&cond, fx);
        let base = fx.narrowed.clone();
        let initial_finally = fx.finally_ended_narrowing.clone();
        let initial_loop_notes = fx.loop_ended_narrowing.clone();
        let initial_notes = fx.ended_shared_narrowing.clone();

        // §367 rule 2a: check the stronger arm first, so that a weaker arm
        // can take its place.
        let consequent_strength = self.place_strength(&c.consequent, fx);
        let alternate_strength = self.place_strength(&c.alternate, fx);
        let reverse = self.is_undefined_token(&c.consequent, fx)
            || (!self.is_undefined_token(&c.alternate, fx)
                && ctx.is_none()
                && consequent_strength < alternate_strength);
        let (first_strength, second_strength) = if reverse {
            (alternate_strength, consequent_strength)
        } else {
            (consequent_strength, alternate_strength)
        };
        let (first_ast, second_ast, first_extra, second_extra) = if reverse {
            (&c.alternate, &c.consequent, else_extra, then_extra)
        } else {
            (&c.consequent, &c.alternate, then_extra, else_extra)
        };
        fx.narrowed = base
            .iter()
            .filter(|key| key.null_place().is_some() || !second_extra.contains(key))
            .cloned()
            .chain(first_extra.clone())
            .collect();
        fx.replace_finally_causes_at_facts();
        let first_ctx = self.leaf_context(first_ast, leaves.as_ref(), ctx);
        // compiler.md §249 rule 1: a branch takes the kind of the context.
        let branch_kind = |leaf_place: bool| match leaf_place {
            true => super::entry::ContextKind::Contextual,
            false => kind,
        };
        self.mark_typed_use(first_ast, crate::check::staying::TypedUse::Join);
        let both_tokens =
            self.is_undefined_token(first_ast, fx) && self.is_undefined_token(second_ast, fx);
        let first = if both_tokens {
            self.null_literal(self.pos(first_ast.span()))
        } else {
            match void_leaves {
                Some(place) => self.check_void_leaf(
                    first_ast,
                    first_ctx.as_ref(),
                    branch_kind(leaves.is_some()),
                    place,
                    fx,
                ),
                None if list_candidate => {
                    self.check_function_list_element(first_ast, first_ctx.as_ref(), fx)
                }
                None => self.check_expr_as(
                    first_ast,
                    first_ctx.as_ref(),
                    branch_kind(leaves.is_some()),
                    fx,
                ),
            }
        };
        self.clear_typed_use(first_ast);
        let first_facts = fx.narrowed.clone();
        let first_finally = fx.finally_ended_narrowing.clone();
        let first_loop_notes = fx.loop_ended_narrowing.clone();
        let first_notes = fx.ended_shared_narrowing.clone();

        // §300 rule 1: discarded branches are independent statements,
        // so a literal does not take a sized or alias type from its peer.
        let literal_ctx = if void_leaves != Some(super::VoidLeafPlace::Statement)
            && ctx.is_none()
            && second_strength.takes_place_from(first_strength)
        {
            self.literal_context(&first.ty)
        } else {
            None
        };
        fx.finally_ended_narrowing = initial_finally;
        fx.loop_ended_narrowing = initial_loop_notes;
        fx.ended_shared_narrowing = initial_notes;
        fx.narrowed = base
            .iter()
            .filter(|key| key.null_place().is_some() || !first_extra.contains(key))
            .cloned()
            .chain(second_extra)
            .collect();
        fx.replace_finally_causes_at_facts();
        let second_ctx =
            self.leaf_context(second_ast, leaves.as_ref(), ctx.or(literal_ctx.as_ref()));
        let second_kind = match ctx {
            None if leaves.is_none() => super::entry::ContextKind::Hint,
            _ => branch_kind(leaves.is_some()),
        };
        self.mark_typed_use(second_ast, crate::check::staying::TypedUse::Join);
        let second = if both_tokens
            || (void_leaves == Some(super::VoidLeafPlace::Statement)
                && self.is_undefined_token(second_ast, fx))
        {
            self.null_literal(self.pos(second_ast.span()))
        } else if let Some(value) = self.undefined_value_at(second_ast, &first.ty, true, fx) {
            value
        } else {
            match void_leaves {
                Some(place) => {
                    self.check_void_leaf(second_ast, second_ctx.as_ref(), second_kind, place, fx)
                }
                None if list_candidate => {
                    self.check_function_list_element(second_ast, second_ctx.as_ref(), fx)
                }
                None => self.check_expr_as(second_ast, second_ctx.as_ref(), second_kind, fx),
            }
        };
        self.clear_typed_use(second_ast);
        let first_possible: HashSet<_> = first_facts.union(&first_notes).cloned().collect();
        let second_possible: HashSet<_> = fx
            .narrowed
            .union(&fx.ended_shared_narrowing)
            .cloned()
            .collect();
        note_paths.extend_facts(first_possible.intersection(&second_possible).cloned());
        let joined = first_facts.intersection(&fx.narrowed).cloned().collect();
        let (mut then, mut els) = if reverse {
            (second, first)
        } else {
            (first, second)
        };
        fx.merge_finally_causes(&first_finally, &first_facts);
        fx.narrowed = joined;
        fx.ended_shared_narrowing.extend_facts(first_notes);
        fx.merge_loop_notes(&first_loop_notes);
        fx.finish_narrowing_join(&note_paths);

        let undefined_join =
            self.is_undefined_token(&c.consequent, fx) || self.is_undefined_token(&c.alternate, fx);
        let undefined_type =
            if undefined_join && void_leaves != Some(super::VoidLeafPlace::Statement) {
                let peer = if both_tokens {
                    ctx.cloned().unwrap_or(Type::Null)
                } else if reverse {
                    els.ty.clone()
                } else {
                    then.ty.clone()
                };
                if peer == Type::Error {
                    Some(Type::Error)
                } else if peer.absence() == Some(crate::types::Absence::Undefined) {
                    Some(peer)
                } else if !both_tokens && self.allows_nullable(&peer) && peer.absence().is_none() {
                    Some(Type::nullable_spelled(
                        peer,
                        crate::types::Absence::Undefined,
                    ))
                } else {
                    if both_tokens {
                        self.reject_subset(
                            RejectionSite::ConditionalJoinGeneralUnionAndUndefined,
                            "conditional branches have no common type: `undefined` and `undefined`",
                            pos.clone(),
                        );
                    }
                    Some(Type::Error)
                }
            } else {
                None
            };
        // compiler.md §242 rule 1a and §244 rule 2: the outer conditional
        // places each leaf after all of them are checked.
        self.reject_never_null_join(&then, &els, fx);
        let declared_types = (then.ty.clone(), els.ty.clone());
        let nested = leaves.as_ref().is_some_and(|leaves| leaves.nested);
        if let Some(leaves) = leaves.as_ref().filter(|leaves| !leaves.nested) {
            self.place_callback_leaves(&mut then, &mut els, leaves, fx);
        }
        // compiler.md §300 rule 1: statement branches need no common
        // type. A lambda body keeps §258 rule 3.
        let void_join = void_leaves.and_then(|place| self.void_leaf_join(&then, &els, ctx, place));
        // §305 rules 1 and 4: only the context-free list consumer defers
        // placement to its selection. Other contexts place the leaves here.
        let function_candidate = (list_candidate
            && ctx.is_some_and(|ty| matches!(self.apparent_type(ty), Type::Func(_)))
            && leaves.is_none()
            && void_leaves.is_none())
        .then(|| self.place_function_list(&mut [&mut then, &mut els], fx))
        .flatten();
        let binding_join = self.conditional_join(&then.ty, &els.ty).filter(|ty| {
            self.typed_use_at(c.span) == Some(crate::check::staying::TypedUse::Binding)
                && ctx.is_some_and(|ty| {
                    self.apparent_type(ty).absence() == Some(crate::types::Absence::Undefined)
                })
                && self.apparent_type(ty).absence() == Some(crate::types::Absence::Null)
        });
        let ty = if let Some(ty) = undefined_type {
            ty
        } else if self.apparent_type(&declared_types.0) == Type::Null
            && self.apparent_type(&declared_types.1) == Type::Null
        {
            Type::Null
        } else if let Some(ty) = void_join {
            ty
        } else if nested {
            then.ty.clone()
        } else if self.joins_null_and_undefined(&then.ty, &els.ty) {
            // §195.1 rule 3: `tsc` types the conditional `T | null | undefined`,
            // with or without a contextual type (§195.11 rule 6).
            self.reject_both_spellings(pos.clone());
            Type::Error
        } else if self.involves_type_parameter(&then.ty) || self.involves_type_parameter(&els.ty) {
            self.generic_union(&then.ty, &els.ty)
        } else if let Some(ty) = function_candidate {
            ty
        } else if let Some(ty) = binding_join {
            // §195.8: the enclosing conversion reports the spelling mismatch.
            ty
        } else if let Some(context) = ctx {
            let errors = self.diags.len();
            self.require_expr_assignable(&mut then, context, fx, "the then branch");
            self.require_expr_assignable(&mut els, context, fx, "the else branch");
            if self.diags.len() != errors
                && self.apparent_type(context).absence() != Some(crate::types::Absence::Undefined)
            {
                return self.err_expr(pos);
            }
            self.join_value_operands(&mut then, &mut els)
                .unwrap_or_else(|| context.clone())
        } else {
            // compiler.md §248 rule 2: function branches take the type that
            // the other branch fits.
            let join = self.join_value_operands(&mut then, &mut els).or_else(|| {
                leaves
                    .is_none()
                    .then(|| self.place_function_list(&mut [&mut then, &mut els], fx))
                    .flatten()
            });
            match join {
                Some(ty) => ty,
                None => {
                    let site = if self.apparent_type(&then.ty).is_numeric()
                        && self.apparent_type(&els.ty).is_numeric()
                    {
                        RejectionSite::ConditionalJoinSizedOperandWidths
                    } else {
                        RejectionSite::ConditionalJoinGeneralUnionAndUndefined
                    };
                    self.reject_subset(
                        site,
                        format!(
                            "conditional branches have no common type: `{}` and `{}`",
                            self.type_name(&declared_types.0),
                            self.type_name(&declared_types.1),
                        ),
                        pos.clone(),
                    );
                    Type::Error
                }
            }
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Cond {
                cond: Box::new(cond),
                then: Box::new(then),
                els: Box::new(els),
            },
            ty,
            pos,
        }
    }
}
