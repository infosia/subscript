//! Checks the operator expressions, `yield`, and `as`.

use crate::check::rejection::RejectionSite;
use crate::check::string_operand::StringOperand;
use oxc_ast::ast;
use oxc_span::GetSpan;

use crate::check::narrowing_fact::FactSet;
use crate::check::{static_member_symbol, Checker, FnCtx};
use crate::diag::Pos;
use crate::hir::{self, BinOp, Callee, ExprKind};
use crate::types::Type;

use super::{
    assign_binary_op, is_place_expr, unparen_expr, write_spelling, BinResult, BinUse, Place,
    PlaceSource, WriteExpression,
};

impl<'p> Checker<'p> {
    pub(super) fn stabilize_compound_operand(
        &mut self,
        expr: hir::Expr,
        label: &str,
        prefix: &mut crate::check::SyntheticPrefix,
    ) -> hir::Expr {
        if is_place_expr(&expr) {
            return expr;
        }
        let id = self.next_compound_local_id;
        self.next_compound_local_id += 1;
        let name = format!("[[compound#{id}.{label}]]");
        let ty = expr.ty.clone();
        let pos = expr.pos.clone();
        prefix.push(hir::Stmt::Let {
            name: name.clone(),
            ty: ty.clone(),
            mutable: false,
            dispose: false,
            init: expr,
            pos: pos.clone(),
        });
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Local(name, ty.clone(), false),
            ty,
            pos,
        }
    }

    pub(super) fn check_update(
        &mut self,
        u: &ast::UpdateExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        statement_position: bool,
        mut prefix: Option<&mut crate::check::SyntheticPrefix>,
    ) -> hir::Expr {
        let source = match &u.argument {
            ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(ident) => {
                PlaceSource::Ident(ident)
            }
            expression if expression.as_member_expression().is_some() => {
                match expression.as_member_expression() {
                    Some(member) => PlaceSource::Member(member),
                    None => PlaceSource::Unsupported,
                }
            }
            _ => PlaceSource::Unsupported,
        };
        let place = self.check_assign_target(source, true, fx, &pos);
        #[cfg(test)]
        place.record_kind();
        if !statement_position {
            match &place {
                Place::IndexSignature { .. } => {
                    let spelling = write_spelling(WriteExpression::Update(u), "a[i]");
                    self.reject_subset(
                        RejectionSite::IndexUpdateExpressionValue,
                        format!("{spelling} cannot be used as a value"),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                Place::Accessor {
                    class,
                    receiver,
                    name,
                    ..
                } => {
                    let target = receiver.as_ref().map_or_else(
                        || format!("{}.{name}", self.classes[class.0].name),
                        |_| format!("x.{name}"),
                    );
                    let spelling = write_spelling(WriteExpression::Update(u), &target);
                    self.reject_subset(
                        RejectionSite::AccessorUpdateExpressionValue,
                        format!("{spelling} cannot be used as a value"),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                _ => {}
            }
        }
        let target_ty = self.apparent_type(place.ty());
        if !self.apparent_type(&target_ty).is_numeric()
            && !matches!(
                self.apparent_type(&target_ty),
                Type::GenericNumber | Type::Error
            )
        {
            let name = self.type_name(&target_ty);
            self.reject_subset(
                RejectionSite::UpdateNonNumericTarget,
                format!("`++`/`--` require a numeric target, got `{}`", name),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        if target_ty == Type::F16 {
            self.reject_subset(
                RejectionSite::HalfFloatUpdate,
                "arithmetic on `f16` is not supported; compute via `as f32`",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let op = if u.operator == ast::UpdateOperator::Increment {
            BinOp::Add
        } else {
            BinOp::Sub
        };
        let one = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: if target_ty.is_float() {
                ExprKind::Float(1.0)
            } else {
                ExprKind::Int(1)
            },
            ty: target_ty.clone(),
            pos: pos.clone(),
        };
        match place {
            Place::IndexSignature {
                receiver,
                index,
                signature,
                pos: target_pos,
            } => {
                if signature.readonly {
                    self.reject_subset(
                        RejectionSite::ReadonlyIndexUpdate,
                        "`a[i] = v` cannot write through a readonly index signature",
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let prefix = prefix
                    .as_deref_mut()
                    .expect("a statement update must provide compound-write storage");
                let receiver = self.stabilize_compound_operand(receiver, "receiver", prefix);
                let index = self.stabilize_compound_operand(index, "index", prefix);
                let read = Place::IndexSignature {
                    receiver: receiver.clone(),
                    index: index.clone(),
                    signature: signature.clone(),
                    pos: target_pos,
                }
                .into_read(self);
                let binary_op = assign_binary_op(op).expect("an update operator is binary");
                let result = self.bin_result(
                    binary_op,
                    read,
                    one,
                    pos.clone(),
                    BinUse::CompoundAssignment,
                );
                if result.terminal {
                    return result.expr;
                }
                let mut result = result;
                self.require_expr_assignable(
                    &mut result.expr,
                    &signature.element_ty,
                    fx,
                    "the assignment",
                );
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Call {
                        reference_writes: Vec::new(),
                        empty_removal: crate::hir::EmptyRemoval::Trap,
                        box_fill: false,
                        callee: Callee::Method {
                            recv: Box::new(receiver),
                            name: hir::Symbol::from_full_text("set"),
                        },
                        args: vec![index, result.expr],
                    },
                    ty: Type::Void,
                    pos,
                }
            }
            Place::Accessor {
                class,
                receiver,
                name,
                ty,
                pos: target_pos,
            } => {
                let write_name = format!("{name}=");
                let signature = if receiver.is_some() {
                    self.class_sigs[class.0].methods.get(&write_name).cloned()
                } else {
                    self.class_sigs[class.0]
                        .static_methods
                        .get(&write_name)
                        .cloned()
                };
                let Some(signature) = signature else {
                    let target = receiver.as_ref().map_or_else(
                        || format!("{}.{name}", self.classes[class.0].name),
                        |_| format!("x.{name}"),
                    );
                    let spelling = write_spelling(WriteExpression::Update(u), &target);
                    self.reject_subset(
                        RejectionSite::ReadonlyAccessorUpdate,
                        format!("{spelling} cannot write through a read-only accessor"),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                };
                let receiver = receiver.map(|receiver| {
                    let prefix =
                        prefix.expect("a statement update must provide compound-write storage");
                    self.stabilize_compound_operand(receiver, "receiver", prefix)
                });
                let read = Place::Accessor {
                    class,
                    receiver: receiver.clone(),
                    name: name.clone(),
                    ty,
                    pos: target_pos,
                }
                .into_read(self);
                let binary_op = assign_binary_op(op).expect("an update operator is binary");
                let result = self.bin_result(
                    binary_op,
                    read,
                    one,
                    pos.clone(),
                    BinUse::CompoundAssignment,
                );
                if result.terminal {
                    return result.expr;
                }
                let Some(parameter) = signature.params.first() else {
                    self.reject_subset(
                        RejectionSite::UpdateSetterParameterMissing,
                        format!("write accessor `{name}` has no parameter signature"),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                };
                let mut result = result;
                self.require_expr_assignable(
                    &mut result.expr,
                    parameter.ty(),
                    fx,
                    "the assignment",
                );
                let callee = if let Some(receiver) = receiver {
                    Callee::Method {
                        recv: Box::new(receiver),
                        name: hir::Symbol::from_full_text(write_name),
                    }
                } else {
                    Callee::Func(hir::Symbol::from_full_text(static_member_symbol(
                        class,
                        &self.classes[class.0].name,
                        &write_name,
                    )))
                };
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Call {
                        reference_writes: Vec::new(),
                        empty_removal: crate::hir::EmptyRemoval::Trap,
                        box_fill: false,
                        callee,
                        args: vec![result.expr],
                    },
                    ty: Type::Void,
                    pos,
                }
            }
            place => {
                let target = place.into_read(self);
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Assign {
                        update: Some(if u.prefix {
                            hir::UpdateKind::Prefix
                        } else {
                            hir::UpdateKind::Postfix
                        }),
                        op: Some(op),
                        target: Box::new(target),
                        value: Box::new(one),
                    },
                    ty: target_ty,
                    pos,
                }
            }
        }
    }

    pub(super) fn check_bin(
        &mut self,
        b: &ast::BinaryExpression,
        ctx: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        use ast::BinaryOperator as B;
        self.void_leaf_place.take();
        if b.operator == B::Addition {
            self.permit_descriptor(&b.left, crate::check::descriptor_read::Permit::Value);
            self.permit_descriptor(&b.right, crate::check::descriptor_read::Permit::Value);
        }
        if matches!(
            b.operator,
            B::Equality | B::Inequality | B::StrictEquality | B::StrictInequality
        ) {
            self.permit_descriptor(&b.left, crate::check::descriptor_read::Permit::Value);
            self.permit_descriptor(&b.right, crate::check::descriptor_read::Permit::Value);
            self.mark_typed_use(&b.left, crate::check::staying::TypedUse::Equality);
            self.mark_typed_use(&b.right, crate::check::staying::TypedUse::Equality);
            let presence = self.check_absence_presence_comparison(b, fx, pos.clone());
            self.clear_typed_use(&b.left);
            self.clear_typed_use(&b.right);
            if let Some(presence) = presence {
                return presence;
            }
            if let Some(rejected) = self.reject_optional_parameter_null_test(b, fx, pos.clone()) {
                return rejected;
            }
        }
        match b.operator {
            B::Instanceof => self.check_instanceof(b, fx, pos),
            B::In | B::Exponential => {
                self.reject_subset(
                    if b.operator == B::In {
                        RejectionSite::InOperator
                    } else {
                        RejectionSite::ExponentOperator
                    },
                    "operator outside the decided surface",
                    pos.clone(),
                );
                self.err_expr(pos)
            }
            _ => {
                let arith = matches!(
                    b.operator,
                    B::Addition | B::Subtraction | B::Multiplication | B::Division | B::Remainder
                );
                // §367 rule 6: an operation whose operands each take a
                // literal place gives the type of its place to each operand.
                let bitwise = matches!(
                    b.operator,
                    B::BitwiseOR
                        | B::BitwiseAnd
                        | B::BitwiseXOR
                        | B::ShiftLeft
                        | B::ShiftRight
                        | B::ShiftRightZeroFill
                );
                // §367 rule 2a: the strength of each operand decides the
                // order of the checks and the place that one gives the other.
                let left_strength = self.place_strength(&b.left, fx);
                let right_strength = self.place_strength(&b.right, fx);
                let outer: Option<Type> = if arith
                    || (bitwise
                        && self.numeric_place(ctx).is_some()
                        && left_strength.is_literal_form()
                        && right_strength.is_literal_form())
                {
                    ctx.cloned()
                } else {
                    None
                };
                if outer.is_some() {
                    self.mark_operand_calls(&b.left);
                    self.mark_operand_calls(&b.right);
                }
                // The stronger operand is checked first, and a weaker
                // operand takes its place from it.
                // compiler.md §395 rule 1: equality gives each operand its own use.
                let equality = matches!(
                    b.operator,
                    B::Equality | B::Inequality | B::StrictEquality | B::StrictInequality
                );
                // §452 rule 3a: check operands with their place types, then
                // keep the permit only when addition has a string operand.
                if b.operator == B::Addition {
                    self.mark_typed_use(&b.left, crate::check::staying::TypedUse::String);
                    self.mark_typed_use(&b.right, crate::check::staying::TypedUse::String);
                }
                if equality {
                    self.mark_typed_use(&b.left, crate::check::staying::TypedUse::Equality);
                    self.mark_typed_use(&b.right, crate::check::staying::TypedUse::Equality);
                }
                let left_facts;
                let left_never;
                let right_never;
                let (mut left, mut right) = if left_strength < right_strength {
                    let r = self.check_expr(&b.right, outer.as_ref(), fx);
                    right_never = self.is_never_value(&r, fx);
                    let c = self.binary_literal_context(&r.ty, b.operator).or(outer);
                    let l = self.check_expr(&b.left, c.as_ref(), fx);
                    left_never = self.is_never_value(&l, fx);
                    left_facts = (b.operator == B::Addition).then(|| fx.narrowed.clone());
                    (l, r)
                } else {
                    let left = self.check_expr(&b.left, outer.as_ref(), fx);
                    left_never = self.is_never_value(&left, fx);
                    left_facts = (b.operator == B::Addition).then(|| fx.narrowed.clone());
                    let c = if right_strength.takes_place_from(left_strength) {
                        self.binary_literal_context(&left.ty, b.operator).or(outer)
                    } else {
                        outer
                    };
                    let right = self.check_expr(&b.right, c.as_ref(), fx);
                    right_never = self.is_never_value(&right, fx);
                    (left, right)
                };
                if b.operator == B::Addition
                    && !(self.apparent_type(&left.ty) == Type::Str
                        && self.apparent_type(&right.ty) == Type::Str
                        && !(self.defaulted_descriptor_read(&left)
                            && self.defaulted_descriptor_read(&right)))
                {
                    for (operand, value) in [(&b.left, &left), (&b.right, &right)] {
                        let span = Self::descriptor_operand_span(operand);
                        self.staying.descriptor_permits.remove(&self.pos(span));
                        if unparen_expr(operand).as_member_expression().is_some() {
                            self.decide_descriptor_read(value);
                        }
                    }
                }
                if b.operator == B::Addition {
                    self.clear_typed_use(&b.left);
                    self.clear_typed_use(&b.right);
                }
                if b.operator == B::Addition
                    && self.apparent_type(&left.ty) != Type::Error
                    && self.apparent_type(&right.ty) != Type::Error
                {
                    if !matches!(
                        self.apparent_type(&right.ty),
                        Type::Str | Type::StringAlias(_)
                    ) || right_never
                    {
                        let current = std::mem::replace(&mut fx.narrowed, left_facts.unwrap());
                        self.reject_string_addition_read(&left, fx);
                        fx.narrowed = current;
                    }
                    if !matches!(
                        self.apparent_type(&left.ty),
                        Type::Str | Type::StringAlias(_)
                    ) || left_never
                    {
                        self.reject_string_addition_read(&right, fx);
                    }
                }
                if equality {
                    self.clear_typed_use(&b.left);
                    self.clear_typed_use(&b.right);
                }
                if matches!(b.operator, B::StrictEquality | B::StrictInequality) {
                    if let (Some(l), Some(r)) =
                        (self.operand_spelling(&left), self.operand_spelling(&right))
                    {
                        if l != r {
                            let literal = self.apparent_type(&left.ty) == Type::Null
                                || self.apparent_type(&right.ty) == Type::Null;
                            self.reject_strict_across_spellings(b.operator, literal, pos.clone());
                            // §195.3 rule 4: a comparison with the `null` literal
                            // stays an absence test, so narrowing reports nothing more.
                            if !literal {
                                return self.err_expr(pos);
                            }
                        }
                    }
                }
                if matches!(
                    b.operator,
                    B::Equality | B::Inequality | B::StrictEquality | B::StrictInequality
                ) {
                    if self.apparent_type(&right.ty) == Type::Null {
                        self.restore_nullable_storage(&mut left);
                    }
                    if self.apparent_type(&left.ty) == Type::Null {
                        self.restore_nullable_storage(&mut right);
                    }
                }
                self.check_literal_equality(b, &left, &right, fx);
                self.check_mirror_constant_equality(b, fx);
                let left_literal = self.checked_string_literal_operand(&b.left, &left, fx);
                let right_literal = self.checked_string_literal_operand(&b.right, &right, fx);
                self.convert_string_operand(
                    &mut left,
                    StringOperand::Binary {
                        op: b.operator,
                        other: &mut right,
                        literal: right_literal.as_deref(),
                        compound: false,
                        left: true,
                    },
                );
                self.convert_string_operand(
                    &mut right,
                    StringOperand::Binary {
                        op: b.operator,
                        other: &mut left,
                        literal: left_literal.as_deref(),
                        compound: false,
                        left: false,
                    },
                );
                self.bin_result(b.operator, left, right, pos, BinUse::Expression)
                    .expr
            }
        }
    }

    /// Checks the sole legal `undefined` appearance (§43).
    fn check_absence_presence_comparison(
        &mut self,
        binary: &ast::BinaryExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> Option<hir::Expr> {
        let left_undefined = self.is_undefined_token(&binary.left, fx);
        let right_undefined = self.is_undefined_token(&binary.right, fx);
        if !left_undefined && !right_undefined {
            return None;
        }

        let undefined_source = if left_undefined {
            &binary.left
        } else {
            &binary.right
        };
        if left_undefined && right_undefined {
            self.reject_subset(
                RejectionSite::UndefinedEqualityPair,
                format!(
                    "{}; compare it with a nullable value, an absence-capable descriptor member, or an optional parameter",
                    crate::check::diagnostic_text::UNDEFINED_PLACES
                ),
                self.pos(undefined_source.span()),
            );
            return Some(self.err_expr(pos));
        }

        let member_source = if left_undefined {
            &binary.right
        } else {
            &binary.left
        };
        let negated = matches!(
            binary.operator,
            ast::BinaryOperator::Inequality | ast::BinaryOperator::StrictInequality
        );
        // compiler.md §406 rule 3: the presence test of an optional parameter.
        if let Some(test) = self.check_presence_test(member_source, negated, fx, pos.clone()) {
            return Some(test);
        }
        let checked = match unparen_expr(member_source) {
            expression if expression.as_member_expression().is_some() => {
                match expression.as_member_expression() {
                    Some(member) => self.check_member_read_inner(member, fx, true, false),
                    None => self.err_expr(pos.clone()),
                }
            }
            other => self.check_expr(other, None, fx),
        };
        if !self.is_absence_capable_member_expr(&checked) {
            return Some(self.check_undefined_absence_comparison(
                binary,
                checked,
                left_undefined,
                self.pos(undefined_source.span()),
                pos,
            ));
        }

        Some(hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::AbsenceTest {
                value: Box::new(checked),
                negated,
            },
            ty: Type::Bool,
            pos,
        })
    }

    /// Checks an absence comparison with the `undefined` token (compiler.md
    /// §195.3). The comparison has the HIR of the same comparison with
    /// `null`.
    fn check_undefined_absence_comparison(
        &mut self,
        binary: &ast::BinaryExpression,
        mut checked: hir::Expr,
        token_left: bool,
        token_pos: Pos,
        pos: Pos,
    ) -> hir::Expr {
        // A narrowed local compares through its storage type, as the
        // comparison with `null` does.
        self.restore_nullable_storage(&mut checked);
        let spelling = match self.apparent_type(&checked.ty) {
            Type::Error => return self.err_expr(pos),
            Type::Null => crate::types::Absence::Null,
            Type::Nullable(_, spelling) => spelling,
            _ => {
                self.reject_subset(RejectionSite::UndefinedEqualityNonMember, format!("{}; compare it with a nullable value, an absence-capable descriptor member, or an optional parameter", crate::check::diagnostic_text::UNDEFINED_PLACES), token_pos);
                return self.err_expr(pos);
            }
        };
        if spelling == crate::types::Absence::Null
            && matches!(
                binary.operator,
                ast::BinaryOperator::StrictEquality | ast::BinaryOperator::StrictInequality
            )
        {
            // §195.3 rule 4: the comparison stays an absence test, so
            // narrowing reports nothing more.
            self.reject_strict_across_spellings(binary.operator, true, pos.clone());
        }
        let token = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Null,
            ty: Type::Null,
            pos: token_pos,
        };
        let (left, right) = if token_left {
            (token, checked)
        } else {
            (checked, token)
        };
        self.bin_result(binary.operator, left, right, pos, BinUse::Expression)
            .expr
    }

    /// The absence spelling of an equality operand (compiler.md §195.3
    /// rule 1): the `null` literal type, or the spelling of a nullable type.
    fn operand_spelling(&self, operand: &hir::Expr) -> Option<crate::types::Absence> {
        match self.apparent_type(&operand.ty) {
            Type::Null => Some(crate::types::Absence::Null),
            Type::Nullable(_, spelling) => Some(spelling),
            _ => None,
        }
    }

    /// Rejects `===` or `!==` across spellings (compiler.md §195.3 rule 2).
    /// The message names the loose operator only when one operand is the
    /// `null` literal or the `undefined` token (`literal`).
    fn reject_strict_across_spellings(&mut self, op: ast::BinaryOperator, literal: bool, pos: Pos) {
        let (strict, loose) = if op == ast::BinaryOperator::StrictEquality {
            ("===", "==")
        } else {
            ("!==", "!=")
        };
        let advice = if literal {
            format!("use `{loose}`")
        } else {
            "two absent values are not equal under JavaScript".to_string()
        };
        self.reject_subset(
            RejectionSite::StrictEqualityAcrossSpellings,
            format!("`{strict}` compares a `null` and an `undefined` absence; {advice}"),
            pos,
        );
    }

    fn binary_literal_context(&self, ty: &Type, op: ast::BinaryOperator) -> Option<Type> {
        if matches!(self.apparent_type(ty), Type::StringAlias(_))
            && op == ast::BinaryOperator::Addition
        {
            None
        } else {
            self.literal_context(ty)
        }
    }

    pub(super) fn bin_result(
        &mut self,
        op: ast::BinaryOperator,
        mut left: hir::Expr,
        mut right: hir::Expr,
        pos: Pos,
        use_kind: BinUse,
    ) -> BinResult {
        use ast::BinaryOperator as B;
        let equality_operator = match op {
            B::Equality => Some("=="),
            B::Inequality => Some("!="),
            B::StrictEquality => Some("==="),
            B::StrictInequality => Some("!=="),
            _ => None,
        };
        let compound = use_kind == BinUse::CompoundAssignment;
        self.convert_string_operand(
            &mut left,
            StringOperand::Binary {
                op,
                other: &mut right,
                literal: None,
                compound,
                left: true,
            },
        );
        self.convert_string_operand(
            &mut right,
            StringOperand::Binary {
                op,
                other: &mut left,
                literal: None,
                compound,
                left: false,
            },
        );
        let lt = self.apparent_type(&left.ty);
        let rt = self.apparent_type(&right.ty);
        let parameter =
            self.involves_type_parameter(&left.ty) || self.involves_type_parameter(&right.ty);
        let numeric = |ty: &Type| {
            self.apparent_type(ty).is_numeric()
                || matches!(&self.apparent_type(ty), Type::GenericNumber)
                || (parameter && matches!(self.apparent_type(ty), Type::Enum(_)))
        };
        let numeric_pair = numeric(&lt)
            && numeric(&rt)
            && (lt == rt
                || self.instance_restriction(
                    crate::check::opaque::InstanceRestriction::SizedNumeric,
                    &left.ty,
                )
                || self.instance_restriction(
                    crate::check::opaque::InstanceRestriction::SizedNumeric,
                    &right.ty,
                )
                || matches!(lt, Type::GenericNumber)
                || matches!(rt, Type::GenericNumber));
        let integer_pair = numeric_pair
            && (self.instance_restriction(
                crate::check::opaque::InstanceRestriction::SizedNumeric,
                &left.ty,
            ) || self.instance_restriction(
                crate::check::opaque::InstanceRestriction::SizedNumeric,
                &right.ty,
            ) || ((lt.is_integer() || matches!(lt, Type::GenericNumber))
                && (rt.is_integer() || matches!(rt, Type::GenericNumber))));
        // §143 rule 1a: a parameter compared with itself has overlapping values.
        let same_parameter = left.ty == right.ty && parameter;
        let related_parameter = self.generic_overlap(&left.ty, &right.ty);
        let operand_error = matches!(lt, Type::Error) || matches!(rt, Type::Error);
        let suppress_error = operand_error;
        let mixed_numeric = numeric(&lt) && numeric(&rt) && lt != rt;
        let arithmetic = matches!(
            op,
            B::Addition | B::Subtraction | B::Multiplication | B::Division | B::Remainder
        );
        let left_storage_only = lt == Type::F16
            && !self.instance_restriction(
                crate::check::opaque::InstanceRestriction::SizedNumeric,
                &left.ty,
            );
        let right_storage_only = rt == Type::F16
            && !self.instance_restriction(
                crate::check::opaque::InstanceRestriction::SizedNumeric,
                &right.ty,
            );
        let f16_arithmetic = arithmetic
            && match use_kind {
                BinUse::Expression => left_storage_only || right_storage_only,
                BinUse::CompoundAssignment => left_storage_only,
            };
        if f16_arithmetic {
            self.reject_subset(
                RejectionSite::HalfFloatBinary,
                "arithmetic on `f16` is not supported; compute via `as f32`",
                pos.clone(),
            );
            return BinResult {
                expr: self.err_expr(pos),
                terminal: true,
            };
        }
        let mk = |op: BinOp, ty: Type| hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: if op == BinOp::Add
                && self.apparent_type(&ty) == Type::Str
                && use_kind == BinUse::Expression
            {
                let mut parts = Vec::new();
                self.append_string_parts(&mut parts, left.clone());
                self.append_string_parts(&mut parts, right.clone());
                ExprKind::Template(parts)
            } else {
                ExprKind::Binary {
                    op,
                    left: Box::new(left.clone()),
                    right: Box::new(right.clone()),
                }
            },
            ty,
            pos: pos.clone(),
        };
        let (hop, ty, ok) = match op {
            B::Addition => {
                if (parameter
                    && (lt == Type::Str || rt == Type::Str)
                    && self.instance_restriction(
                        crate::check::opaque::InstanceRestriction::TemplateInterpolation,
                        if lt == Type::Str { &right.ty } else { &left.ty },
                    ))
                    || (use_kind == BinUse::CompoundAssignment && numeric(&lt) && rt == Type::Str)
                    || (lt == Type::Str && rt == Type::Str)
                {
                    (BinOp::Add, Type::Str, true)
                } else if numeric_pair {
                    (BinOp::Add, lt.clone(), true)
                } else {
                    (BinOp::Add, Type::Error, suppress_error)
                }
            }
            B::Subtraction | B::Multiplication | B::Division | B::Remainder => {
                let hop = match op {
                    B::Subtraction => BinOp::Sub,
                    B::Multiplication => BinOp::Mul,
                    B::Division => BinOp::Div,
                    _ => BinOp::Rem,
                };
                if numeric_pair {
                    (hop, lt.clone(), true)
                } else {
                    (hop, Type::Error, suppress_error)
                }
            }
            B::LessThan | B::LessEqualThan | B::GreaterThan | B::GreaterEqualThan => {
                let hop = match op {
                    B::LessThan => BinOp::Lt,
                    B::LessEqualThan => BinOp::Le,
                    B::GreaterThan => BinOp::Gt,
                    _ => BinOp::Ge,
                };
                let comparable = numeric_pair || (matches!(lt, Type::Enum(_)) && lt == rt);
                (
                    hop,
                    Type::Bool,
                    comparable
                        || (parameter
                            && !numeric(&lt)
                            && !numeric(&rt)
                            && !matches!(lt, Type::Nullable(_, _))
                            && !matches!(rt, Type::Nullable(_, _))
                            && self.generic_overlap(&left.ty, &right.ty)
                            && self.instance_restriction(
                                crate::check::opaque::InstanceRestriction::RelationalKind,
                                if self.involves_type_parameter(&left.ty) {
                                    &left.ty
                                } else {
                                    &right.ty
                                },
                            ))
                        || (same_parameter
                            && !matches!(self.apparent_type(&left.ty), Type::Nullable(_, _)))
                        || (parameter
                            && ((self.is_unconstrained_type_parameter(&left.ty)
                                && matches!(rt, Type::Str | Type::Bool))
                                || (self.is_unconstrained_type_parameter(&right.ty)
                                    && matches!(lt, Type::Str | Type::Bool)))),
                )
            }
            B::Equality | B::Inequality | B::StrictEquality | B::StrictInequality => {
                let content = Type::compares_string_content(&lt, &rt);
                let hop = match (matches!(op, B::Equality | B::StrictEquality), content) {
                    (true, true) => BinOp::StrEq,
                    (false, true) => BinOp::StrNe,
                    (true, false) => BinOp::Eq,
                    (false, false) => BinOp::Ne,
                };
                let null_cmp = matches!(
                    (&lt, &rt),
                    (Type::Null, Type::Nullable(_, _))
                        | (Type::Nullable(_, _), Type::Null)
                        | (Type::Null, Type::Null)
                );
                let same_scalar = lt == rt
                    && (lt.is_numeric()
                        || matches!(lt, Type::Bool | Type::Str | Type::Enum(_))
                        || matches!(lt, Type::StringAlias(_))
                        || self.is_reference_class(&lt));
                // §219.1 rule 4: a `C | null` compares with a `C` by identity.
                // compiler.md §407 rule 4: an `A | null` compares with an `A`.
                let admits_value = |nullable: &Type, value: &Type| {
                    matches!(self.apparent_type(nullable), Type::Nullable(inner, _)
                        if self.apparent_type(&inner) == *value
                            && (self.is_reference_class(value)
                                || matches!(self.apparent_type(value), Type::StringAlias(_))))
                };
                let nullable_and_value = admits_value(&lt, &rt) || admits_value(&rt, &lt);
                // §228.1 rule 1: if `T | null` compares with `T`, two
                // `T | null` operands compare by identity. The spellings can
                // differ only for `==` and `!=` (§228.1 rules 3 and 4).
                let nullable_pair = matches!(&rt, Type::Nullable(inner, _)
                    if admits_value(&lt, &self.apparent_type(inner)));
                (
                    hop,
                    Type::Bool,
                    if parameter {
                        related_parameter
                    } else {
                        null_cmp || same_scalar || content || nullable_and_value || nullable_pair
                    },
                )
            }
            B::BitwiseAnd
            | B::BitwiseOR
            | B::BitwiseXOR
            | B::ShiftLeft
            | B::ShiftRight
            | B::ShiftRightZeroFill => {
                let hop = match op {
                    B::BitwiseAnd => BinOp::BitAnd,
                    B::BitwiseOR => BinOp::BitOr,
                    B::BitwiseXOR => BinOp::BitXor,
                    B::ShiftLeft => BinOp::Shl,
                    B::ShiftRight => BinOp::Shr,
                    _ => BinOp::UShr,
                };
                if integer_pair {
                    (hop, lt.clone(), true)
                } else {
                    (hop, Type::Error, suppress_error)
                }
            }
            _ => (BinOp::Add, Type::Error, suppress_error),
        };
        if ok || suppress_error {
            return BinResult {
                expr: mk(
                    hop,
                    if operand_error {
                        Type::Error
                    } else if parameter && numeric(&ty) {
                        Type::GenericNumber
                    } else {
                        ty
                    },
                ),
                terminal: false,
            };
        }
        if use_kind == BinUse::CompoundAssignment && !mixed_numeric {
            let operator = match op {
                B::Addition => "+=",
                B::Subtraction => "-=",
                B::Multiplication => "*=",
                B::Division => "/=",
                B::Remainder => "%=",
                B::BitwiseAnd => "&=",
                B::BitwiseOR => "|=",
                B::BitwiseXOR => "^=",
                B::ShiftLeft => "<<=",
                B::ShiftRight => ">>=",
                B::ShiftRightZeroFill => ">>>=",
                _ => "compound assignment",
            };
            self.reject_subset(
                if matches!((&lt, &rt), (Type::Enum(_), _) | (_, Type::Enum(_))) {
                    RejectionSite::CompoundEnumOperand
                } else if lt == Type::Str || rt == Type::Str {
                    RejectionSite::CompoundStringOperand
                } else {
                    RejectionSite::CompoundInvalidOperand
                },
                format!(
                    "operator `{operator}` is not defined for `{}` and `{}`{}",
                    self.type_name(&lt),
                    self.type_name(&rt),
                    self.null_test_fix_for_exprs(&[&left, &right])
                ),
                pos.clone(),
            );
            return BinResult {
                expr: self.err_expr(pos),
                terminal: false,
            };
        }
        // Q20: Dates are values erasing to i64, but the nominal wall
        // stands both ways — comparison crosses through `getTime()`.
        if lt == Type::Date
            && rt == Type::Date
            && matches!(
                op,
                B::Equality
                    | B::Inequality
                    | B::StrictEquality
                    | B::StrictInequality
                    | B::LessThan
                    | B::LessEqualThan
                    | B::GreaterThan
                    | B::GreaterEqualThan
            )
        {
            self.reject_api_form(
                "Date",
                "direct comparison",
                &equality_operator.map_or_else(
                    || "Date direct comparison".to_string(),
                    |operator| format!("Date direct comparison `{operator}`"),
                ),
                pos.clone(),
            );
            return BinResult {
                expr: self.err_expr(pos),
                terminal: false,
            };
        }
        let ln = self.type_name(&left.ty);
        let rn = self.type_name(&right.ty);
        if mixed_numeric {
            let family = if let Some(operator) = equality_operator {
                format!("comparison `{operator}`")
            } else if matches!(
                op,
                B::BitwiseAnd
                    | B::BitwiseOR
                    | B::BitwiseXOR
                    | B::ShiftLeft
                    | B::ShiftRight
                    | B::ShiftRightZeroFill
            ) {
                "bitwise".to_string()
            } else {
                "arithmetic".to_string()
            };
            self.reject_subset(
                RejectionSite::BinaryMixedNumericTypes,
                format!(
                    "mixed-type {} (`{}` and `{}`) requires an explicit `as` conversion",
                    family, ln, rn
                ),
                pos.clone(),
            );
        } else {
            let site = if equality_operator.is_some() && (lt == Type::Null || rt == Type::Null) {
                RejectionSite::NonNullableNullEquality
            } else if matches!((&lt, &rt), (Type::Enum(_), _) | (_, Type::Enum(_))) {
                if equality_operator.is_some()
                    && matches!((&lt, &rt), (Type::Enum(a), Type::Enum(b)) if a != b)
                {
                    RejectionSite::BinaryInvalidOperand
                } else if (matches!(lt, Type::Enum(_)) && rt.is_numeric())
                    || (matches!(rt, Type::Enum(_)) && lt.is_numeric())
                    || matches!((&lt, &rt), (Type::Enum(_), Type::Enum(_)))
                    || (op == B::Addition && (lt == Type::Str || rt == Type::Str))
                {
                    RejectionSite::BinaryEnumOperand
                } else {
                    RejectionSite::BinaryInvalidOperand
                }
            } else if lt == Type::Str
                && rt == Type::Str
                && matches!(
                    op,
                    B::LessThan | B::LessEqualThan | B::GreaterThan | B::GreaterEqualThan
                )
            {
                RejectionSite::StringRelationalOperand
            } else if lt == Type::Str || rt == Type::Str {
                if op == B::Addition {
                    RejectionSite::BinaryStringOperand
                } else {
                    RejectionSite::BinaryInvalidOperand
                }
            } else if lt == Type::Bool
                && rt == Type::Bool
                && matches!(
                    op,
                    B::LessThan | B::LessEqualThan | B::GreaterThan | B::GreaterEqualThan
                )
            {
                RejectionSite::BooleanRelationalOperand
            } else if equality_operator.is_some()
                && (self.ts_erased_comparable(&lt, &rt) || self.ts_erased_comparable(&rt, &lt))
            {
                RejectionSite::ErasedAssignableEquality
            } else {
                RejectionSite::BinaryInvalidOperand
            };
            self.reject_subset(
                site,
                equality_operator.map_or_else(
                    || {
                        let fix = if op == B::Addition {
                            self.null_test_fix_for_exprs(&[&left, &right])
                        } else {
                            String::new()
                        };
                        format!("operator not defined for `{ln}` and `{rn}`{fix}")
                    },
                    |operator| format!("operator `{operator}` not defined for `{ln}` and `{rn}`"),
                ),
                pos.clone(),
            );
        }
        BinResult {
            expr: self.err_expr(pos),
            terminal: false,
        }
    }

    /// Checks the right operand of `&&` with the facts that hold when the
    /// left operand is true, and of `||` with the facts that hold when it
    /// is false (compiler.md §133). In a statement place the operand is a
    /// statement place (§300 rule 1). A kill inside the operand ends a fact
    /// (§124). Statement paths join as an `if` (§300 rule 5a).
    pub(super) fn check_logical_right(
        &mut self,
        left: &hir::Expr,
        b: &ast::LogicalExpression,
        ctx: Option<&Type>,
        void_leaves: Option<super::VoidLeafPlace>,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        let mut note_paths = fx.narrowing_note_paths();
        let (when_true, when_false) = self.narrowing_paths(left, fx);
        let (extra, skipped_extra) = if b.operator == ast::LogicalOperator::And {
            (when_true, when_false)
        } else {
            (when_false, when_true)
        };
        let mut base = fx.narrowed.clone();
        let skipped_finally = fx.finally_ended_narrowing.clone();
        let skipped_loop_notes = fx.loop_ended_narrowing.clone();
        let initial_notes = fx.ended_shared_narrowing.clone();
        // §452, §378: a test adds its facts without ending a stored null fact.
        let skipped = base
            .iter()
            .filter(|key| key.null_place().is_some() || !extra.contains(key))
            .cloned()
            .chain(skipped_extra.iter().cloned())
            .collect::<crate::check::NarrowingFacts>();
        fx.narrowed = base
            .iter()
            .filter(|key| key.null_place().is_some() || !skipped_extra.contains(key))
            .cloned()
            .chain(extra)
            .collect();
        fx.replace_finally_causes_at_facts();
        let right = match void_leaves {
            Some(place) => self.check_void_leaf(
                &b.right,
                ctx,
                super::entry::ContextKind::Contextual,
                place,
                fx,
            ),
            None => self.check_expr(&b.right, ctx, fx),
        };
        fx.merge_finally_causes(&skipped_finally, &skipped);
        if void_leaves == Some(super::VoidLeafPlace::Statement) {
            // §300 rule 5a: join the executed and skipped statement paths.
            let executed_possible: std::collections::HashSet<_> = fx
                .narrowed
                .union(&fx.ended_shared_narrowing)
                .cloned()
                .collect();
            let skipped_possible: std::collections::HashSet<_> =
                skipped.union(&initial_notes).cloned().collect();
            note_paths.extend_facts(executed_possible.intersection(&skipped_possible).cloned());
            fx.narrowed = fx.narrowed.intersection(&skipped).cloned().collect();
        } else {
            // Keep kills: facts removed inside the operand stay removed.
            base.retain(|key| fx.narrowed.contains(key));
            fx.narrowed = base;
        }
        fx.merge_loop_notes(&skipped_loop_notes);
        fx.finish_narrowing_join(&note_paths);
        right
    }

    pub(super) fn check_yield(
        &mut self,
        y: &ast::YieldExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let (in_generator, known_yield) = fx
            .frames
            .last()
            .map(|f| (f.is_generator, f.yield_ty.clone()))
            .unwrap_or((false, None));
        if !in_generator {
            self.reject_subset(
                if fx.frames.last().is_some_and(|frame| frame.is_async) {
                    RejectionSite::AsyncGeneratorYield
                } else {
                    RejectionSite::YieldOutsideGenerator
                },
                "`yield` is only available inside a `function*` coroutine",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        if y.delegate {
            self.reject_subset(
                RejectionSite::YieldDelegation,
                "`yield*` delegation is not in the decided surface",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let arg = match &y.argument {
            Some(arg) => {
                let mut e = known_yield
                    .as_ref()
                    .and_then(|ty| {
                        self.undefined_value_at(arg, ty, false, fx)
                            .map(|mut value| {
                                value.ty = ty.clone();
                                value
                            })
                    })
                    .unwrap_or_else(|| self.check_expr(arg, known_yield.as_ref(), fx));
                match &known_yield {
                    Some(t) => self.require_expr_assignable(&mut e, &t.clone(), fx, "yield"),
                    None => {
                        if let Some(frame) = fx.frames.last_mut() {
                            frame.yield_ty = Some(e.ty.clone());
                        }
                    }
                }
                if self.apparent_type(&e.ty).holds_async_handle() {
                    let origins = self.expr_async_origins(&e, fx);
                    fx.handle_return_async_origins(&origins);
                }
                Some(Box::new(e))
            }
            None => {
                if let Some(ty) = &known_yield {
                    if !matches!(self.apparent_type(ty), Type::Void | Type::Error) {
                        let name = self.type_name(ty);
                        self.reject_subset(if fx.frames.last().is_some_and(|frame| frame.yield_annotated) { RejectionSite::BareYieldDeclaredNonVoid } else { RejectionSite::BareYieldNonVoid }, format!("a bare `yield;` requires `void`, but the generator element type is `{name}`"), pos.clone());
                    }
                } else if let Some(frame) = fx.frames.last_mut() {
                    frame.yield_ty = Some(Type::Void);
                }
                None
            }
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Yield(arg),
            ty: Type::Void,
            pos,
        }
    }

    pub(super) fn check_as(
        &mut self,
        a: &ast::TSAsExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let target = self.resolve_type(&a.type_annotation);
        // compiler.md §313 rule 2: an assertion supplies lambda context.
        let context = match super::unparen_expr(&a.expression) {
            ast::Expression::ArrowFunctionExpression(_) => Some(&target),
            ast::Expression::ArrayExpression(array)
                if array
                    .elements
                    .iter()
                    .filter_map(crate::check::array_element_expression)
                    .any(|element| {
                        matches!(
                            super::unparen_expr(element),
                            ast::Expression::ArrowFunctionExpression(_)
                        )
                    }) =>
            {
                Some(&target)
            }
            _ => None,
        };
        let mut inner = self.check_expr(&a.expression, context, fx);
        if self.convert_string_operand(&mut inner, StringOperand::Assertion(&target)) {
            return inner;
        }
        let src = inner.ty.clone();
        // compiler.md §374 rule 18: `null as T | null` is the value `null`
        // with the type `T | null`, and it gives no null fact.
        if matches!(inner.kind, ExprKind::Null)
            && matches!(self.apparent_type(&target), Type::Nullable(_, _))
        {
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Cast(Box::new(inner)),
                ty: target,
                pos,
            };
        }
        let generic_cast = (self
            .instance_restriction(crate::check::opaque::InstanceRestriction::CastKind, &src)
            || self.instance_restriction(
                crate::check::opaque::InstanceRestriction::CastKind,
                &target,
            ))
            && self.generic_overlap(&src, &target)
            && !self.contains_callback_identity(&src)
            && !self.contains_callback_identity(&target);
        let concrete_cast =
            !self.involves_type_parameter(&src) && !self.involves_type_parameter(&target);
        let ok = generic_cast
            || matches!(self.apparent_type(&src), Type::Error)
            || matches!(self.apparent_type(&target), Type::Error)
            || (concrete_cast
                && self.apparent_type(&src).is_numeric()
                && self.apparent_type(&target).is_numeric()
                && if self.apparent_type(&(src)) == Type::F16
                    || self.apparent_type(&(target)) == Type::F16
                {
                    matches!(
                        (&self.apparent_type(&src), &self.apparent_type(&target)),
                        (Type::F16, Type::F16 | Type::F32 | Type::F64)
                            | (Type::F32 | Type::F64, Type::F16)
                    )
                } else {
                    true
                })
            || (concrete_cast
                && matches!(self.apparent_type(&src), Type::Enum(_))
                && self.apparent_type(&target).is_integer())
            || (matches!(self.apparent_type(&src), Type::Object)
                && self.is_reference_class(&target))
            || (matches!(&self.apparent_type(&src), Type::Nullable(inner, _) if self.apparent_type(inner) == Type::Object)
                && self.is_reference_class(&target))
            || ((self.in_json_argument || self.in_for_of_subject)
                && self.apparent_type(&(target)) == Type::Object
                && self.is_reference_class(&src));
        if !ok {
            let from_n = self.type_name(&src);
            let to_n = self.type_name(&target);
            // compiler.md §407 rule 6: a conversion of `A | null` to
            // `string` or to `A`, and of `string | null` to `string`,
            // states the null test.
            let nullable_string = matches!(
                (&self.apparent_type(&src), &self.apparent_type(&target)),
                (Type::Nullable(inner, _), Type::Str) if self.apparent_type(inner) == Type::Str
            ) || match (
                self.nullable_alias_context(&src),
                self.apparent_type(&target),
            ) {
                (Some(_), Type::Str) => true,
                (Some(alias), Type::StringAlias(place)) => alias == place,
                _ => false,
            };
            let fix = if nullable_string {
                self.null_test_fix(&[&src])
            } else {
                String::new()
            };
            self.reject_subset(
                if src == target {
                    RejectionSite::IdentityAssertion
                } else if matches!(self.apparent_type(&target), Type::Enum(_))
                    && self.apparent_type(&src).is_integer()
                {
                    RejectionSite::IntegerEnumAssertion
                } else if matches!(
                    (&self.apparent_type(&src), &self.apparent_type(&target)),
                    (Type::Nullable(_, _), Type::Class(_))
                ) {
                    RejectionSite::NullableClassAssertion
                } else if self.apparent_type(&src) == Type::Str
                    && matches!(self.apparent_type(&target), Type::StringAlias(_))
                {
                    RejectionSite::StringAliasAssertion
                } else if nullable_string {
                    RejectionSite::NullableStringAssertion
                } else {
                    RejectionSite::InvalidAssertion
                },
                format!(
                    "`as` converts between sized numerics, enum to integer, or narrows \
                     `object | null` to a class; cannot convert `{}` to `{}`{}",
                    from_n, to_n, fix
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Cast(Box::new(inner)),
            ty: target,
            pos,
        }
    }
}
