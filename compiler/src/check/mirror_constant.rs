//! Mirror constants: the form `declare const X: T & V;` (compiler.md
//! §364), and the names that stand for a numeric literal: a mirror
//! constant and a numeric literal `const` (§364 rule 4a, §367 rule 1).

use super::expr::literal::PlacedNumber;
use super::initializer::TypeState;
use super::rejection::RejectionSite;
use super::{Checker, FnCtx, GlobalSig, ScopeItem};
use crate::diag::Pos;
use crate::hir;
use crate::types::Type;
use oxc_ast::ast;
use std::collections::HashSet;

/// A name that stands for a numeric literal (compiler.md §364 rule 4a,
/// §367 rule 1). A reference takes the type that its place gives the
/// literal of its value.
#[derive(Debug, Clone)]
pub(super) enum LiteralName<'c> {
    /// A typed mirror constant.
    Mirror(&'c MirrorConstant),
    /// A numeric literal `const`: the literal of its initializer.
    Const(PlacedNumber),
}

impl LiteralName<'_> {
    /// The type of a reference where the place gives a literal no type:
    /// `T` for a mirror constant, and the type of the declaration for a
    /// numeric literal `const` (§364 rule 4, §367 rule 2).
    pub(super) fn declared_type(&self) -> Option<Type> {
        match self {
            LiteralName::Mirror(constant) => constant.ty.clone(),
            LiteralName::Const(number) => Some(number.default_type()),
        }
    }

    /// The literal of the value of the name.
    pub(super) fn number(&self) -> PlacedNumber {
        match self {
            LiteralName::Mirror(constant) => constant.number(),
            LiteralName::Const(number) => number.clone(),
        }
    }
}

/// How firmly an operand holds its type where operands give each other a
/// place (compiler.md §367 rule 2a). The order is the order of strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PlaceStrength {
    /// A literal form with no name in it: it has no type of its own.
    Literal,
    /// A literal form that holds a name that stands for a literal: it has
    /// the type of the declaration.
    Name,
    /// Each other expression: it has its type.
    Typed,
}

impl PlaceStrength {
    /// True if an operand of this strength takes its place from a peer of
    /// the strength `peer` (§367 rule 2a). A plain literal takes the place
    /// of each peer. A name takes the place of a typed expression only.
    pub(super) fn takes_place_from(self, peer: PlaceStrength) -> bool {
        self == PlaceStrength::Literal || self < peer
    }

    /// True for a literal form: an operand that a place from outside
    /// gives its type (§364 rule 4a, §367 rule 2a).
    pub(super) fn is_literal_form(self) -> bool {
        self != PlaceStrength::Typed
    }
}

/// The literal of the initializer of a numeric literal `const` (§367
/// rule 1): a numeric literal, a `-` before a numeric literal, or a name
/// that `name` gives the literal of.
pub(super) fn numeric_literal_initializer(
    init: &ast::Expression,
    name: impl FnOnce(&str) -> Option<PlacedNumber>,
) -> Option<PlacedNumber> {
    match super::expr::unparen_expr(init) {
        ast::Expression::NumericLiteral(number) => Some(PlacedNumber::of_literal(number, false)),
        ast::Expression::UnaryExpression(unary)
            if unary.operator == ast::UnaryOperator::UnaryNegation =>
        {
            let ast::Expression::NumericLiteral(number) =
                super::expr::unparen_expr(&unary.argument)
            else {
                return None;
            };
            let mut literal = PlacedNumber::of_literal(number, true);
            literal.spelling = format!("-{}", literal.spelling);
            Some(literal)
        }
        ast::Expression::Identifier(id) => name(id.name.as_str()),
        _ => None,
    }
}

/// The value and the type of a mirror constant.
#[derive(Debug, Clone)]
pub(crate) struct MirrorConstant {
    /// The exact value.
    pub value: i128,
    /// The declared type, or `None` after a diagnostic at the name.
    pub ty: Option<Type>,
}

impl MirrorConstant {
    /// The integer literal of the value (§364 rule 4).
    pub(super) fn number(&self) -> PlacedNumber {
        PlacedNumber {
            spelling: self.value.to_string(),
            value: self.value as f64,
            fractional: false,
            exact: Some(Some(self.value)),
        }
    }
}

/// The intersection of a mirror variable declarator in the form
/// `declare const X: <intersection>;` with no value (§364 rule 1). Pass B
/// checks the members.
pub(super) fn typed_mirror_constant<'b, 'a>(
    v: &'b ast::VariableDeclaration<'a>,
    d: &'b ast::VariableDeclarator<'a>,
) -> Option<&'b ast::TSIntersectionType<'a>> {
    if !matches!(d.id, ast::BindingPattern::BindingIdentifier(_))
        || !v.declare
        || v.kind != ast::VariableDeclarationKind::Const
        || d.init.is_some()
    {
        return None;
    }
    match &d.type_annotation.as_ref()?.type_annotation {
        ast::TSType::TSIntersectionType(intersection) => Some(intersection),
        _ => None,
    }
}

/// The exact value of an integer literal type `V`, with a `-` before it
/// for a negative value (§364 rule 2). The reader is the one reader of an
/// integer spelling (§72 rule 1), so a fraction or an exponent gives `None`.
fn integer_literal_type(ty: &ast::TSType) -> Option<i128> {
    let ast::TSType::TSLiteralType(literal) = ty else {
        return None;
    };
    let (number, negate) = match &literal.literal {
        ast::TSLiteral::NumericLiteral(number) => (number, false),
        ast::TSLiteral::UnaryExpression(unary)
            if unary.operator == ast::UnaryOperator::UnaryNegation =>
        {
            let ast::Expression::NumericLiteral(number) = &unary.argument else {
                return None;
            };
            (number, true)
        }
        _ => return None,
    };
    super::parse_integer_spelling(number.raw.as_deref()?, negate)
}

impl<'p> Checker<'p> {
    /// Pass B for `declare const X: T & V;` (§364 rules 1 to 3). A form
    /// outside the rules is one S100 at the declared name, and the
    /// constant has no type, so a use reports nothing more.
    pub(super) fn resolve_typed_mirror_constant(
        &mut self,
        file: usize,
        name: &str,
        intersection: &ast::TSIntersectionType,
        pos: Pos,
    ) {
        let checked = self.typed_mirror_constant_value(name, intersection, pos);
        let symbol = self.declaration_symbol(file, name);
        let ty = checked.as_ref().map_or(Type::Error, |(_, ty)| ty.clone());
        self.ambient_int_consts.insert(
            symbol.clone(),
            MirrorConstant {
                value: checked.as_ref().map_or(0, |(value, _)| *value),
                ty: checked.map(|(_, ty)| ty),
            },
        );
        self.global_sigs.insert(
            symbol,
            GlobalSig {
                annotated: true,
                named_lambda: false,
                lambda_defaults: None,
                function_value_required: None,
                state: TypeState::decided(ty),
                initializer: None,
                mutable: false,
            },
        );
    }

    fn typed_mirror_constant_value(
        &mut self,
        name: &str,
        intersection: &ast::TSIntersectionType,
        pos: Pos,
    ) -> Option<(i128, Type)> {
        let [scalar, literal] = intersection.types.as_slice() else {
            self.reject_mirror_constant(
                format!(
                    "mirror constant `{name}` has {} intersection members; the form is \
                     `declare const X: T & V;`",
                    intersection.types.len()
                ),
                pos,
            );
            return None;
        };
        let ty = self.resolve_type(scalar);
        if matches!(self.apparent_type(&ty), Type::Error) {
            return None;
        }
        let Some((lo, hi)) = self.apparent_type(&ty).int_bounds() else {
            let type_name = self.type_name(&ty);
            self.reject_mirror_constant(
                format!(
                    "mirror constant `{name}` has the type `{type_name}`; the form is \
                     `declare const X: T & V;` with a sized integer type `T` or an alias of one"
                ),
                pos,
            );
            return None;
        };
        let Some(value) = integer_literal_type(literal) else {
            self.reject_mirror_constant(
                format!(
                    "the value of mirror constant `{name}` is not an integer literal; the form \
                     is `declare const X: T & V;` with an integer literal `V`"
                ),
                pos,
            );
            return None;
        };
        if value < lo || value > hi {
            let type_name = self.type_name(&ty);
            self.reject_mirror_constant(
                format!(
                    "mirror constant `{name}` has the value {value}, which is out of range \
                     for `{type_name}`; the form is `declare const X: T & V;` with a value `V` \
                     of `T`"
                ),
                pos,
            );
            return None;
        }
        Some((value, ty))
    }

    fn reject_mirror_constant(&mut self, message: String, pos: Pos) {
        self.reject_subset(RejectionSite::MirrorVariableForm, message, pos);
    }

    /// A reference to a mirror constant. A typed constant takes the type
    /// that the place gives the integer literal of its value, and the type
    /// `T` where a literal takes `i32` (§364 rules 4 and 5). It is an
    /// integer constant in HIR, so no tier has a global for it (rule 6).
    pub(super) fn mirror_constant_reference(
        &mut self,
        constant: MirrorConstant,
        ctx: Option<&Type>,
        pos: Pos,
    ) -> hir::Expr {
        let Some(ty) = constant.ty.clone() else {
            return self.err_expr(pos);
        };
        self.number_at_place(constant.number(), ty, ctx, pos)
    }

    /// The typed mirror constant that `expr` reads directly, in
    /// parentheses or not. A local of the same name hides it.
    pub(super) fn placed_mirror_constant(
        &self,
        expr: &ast::Expression,
        fx: &FnCtx,
    ) -> Option<&MirrorConstant> {
        match self.literal_name(expr, fx)? {
            LiteralName::Mirror(constant) => Some(constant),
            LiteralName::Const(_) => None,
        }
    }

    /// The name that `expr` reads directly, in parentheses or not, if the
    /// name stands for a numeric literal (§364 rule 4a, §367 rule 1). A
    /// local of the same name hides a module name.
    pub(super) fn literal_name(
        &self,
        expr: &ast::Expression,
        fx: &FnCtx,
    ) -> Option<LiteralName<'_>> {
        let ast::Expression::Identifier(id) = super::expr::unparen_expr(expr) else {
            return None;
        };
        self.literal_name_of(id.name.as_str(), fx)
    }

    /// [`Self::literal_name`] for the name `name`.
    pub(super) fn literal_name_of(&self, name: &str, fx: &FnCtx) -> Option<LiteralName<'_>> {
        if let Some(scope) = fx.scopes.iter().rev().find(|scope| scope.owns(name)) {
            return scope
                .numeric_literals
                .get(name)
                .cloned()
                .map(LiteralName::Const);
        }
        self.module_literal_name(name, |_| false)
    }

    /// The module name `name` that stands for a numeric literal, where
    /// `shadowed` names each local binding.
    fn module_literal_name(
        &self,
        name: &str,
        shadowed: impl Fn(&str) -> bool,
    ) -> Option<LiteralName<'_>> {
        if shadowed(name) {
            return None;
        }
        let Some(ScopeItem::Global(symbol)) = self.type_scope_item(name) else {
            return None;
        };
        if let Some(constant) = self.ambient_int_consts.get(&symbol) {
            return constant
                .ty
                .is_some()
                .then_some(LiteralName::Mirror(constant));
        }
        self.global_numeric_literal(&symbol, &mut HashSet::new())
            .map(LiteralName::Const)
    }

    /// The literal of the module numeric literal `const` `symbol` (§367
    /// rule 1). An import and a re-export bind the symbol of the
    /// declaration, so each reaches the literal. A mirror constant is not
    /// a numeric literal `const`.
    pub(super) fn global_numeric_literal(
        &self,
        symbol: &str,
        seen: &mut HashSet<String>,
    ) -> Option<PlacedNumber> {
        if self.ambient_int_consts.contains_key(symbol) || !seen.insert(symbol.to_string()) {
            return None;
        }
        let sig = self.global_sigs.get(symbol)?;
        if sig.mutable || sig.annotated {
            return None;
        }
        let init = sig.initializer.as_ref()?;
        numeric_literal_initializer(&init.expression, |name| {
            let binding = self.file_scopes.get(init.file)?.get(name)?;
            let ScopeItem::Global(next) = &binding.item else {
                return None;
            };
            if binding.type_only {
                return None;
            }
            self.global_numeric_literal(next, seen)
        })
    }

    /// The type of a module name that stands for a numeric literal and
    /// that a parameter property reads as its default (§364 rule 4, §367
    /// rule 2: the place gives a literal no type). A constructor parameter
    /// of the same name hides the name.
    pub(super) fn default_literal_name_type(
        &self,
        class: &ast::Class,
        default: &ast::Expression,
    ) -> Option<Type> {
        let ast::Expression::Identifier(id) = super::expr::unparen_expr(default) else {
            return None;
        };
        let parameters = class.body.body.iter().find_map(|member| match member {
            ast::ClassElement::MethodDefinition(method)
                if method.kind == ast::MethodDefinitionKind::Constructor =>
            {
                Some(&method.value.params)
            }
            _ => None,
        });
        let shadowed = |name: &str| {
            parameters.is_some_and(|parameters| {
                parameters.items.iter().any(|parameter| {
                    matches!(&parameter.pattern,
                        ast::BindingPattern::BindingIdentifier(binding) if binding.name == name)
                })
            })
        };
        self.module_literal_name(id.name.as_str(), shadowed)?
            .declared_type()
    }

    /// A reference to a numeric literal `const` in the place `ctx`. If the
    /// place has a numeric type other than the type of the declaration,
    /// the reference is the literal of its value at that type (§367 rules
    /// 2 and 3). Otherwise it is `None`, and the reference is a read of
    /// the binding.
    pub(super) fn numeric_literal_reference(
        &mut self,
        number: PlacedNumber,
        ctx: Option<&Type>,
        pos: Pos,
    ) -> Option<hir::Expr> {
        let declared = number.default_type();
        let place = self.numeric_place(ctx)?;
        if place == declared {
            return None;
        }
        Some(self.number_at_place(number, declared, ctx, pos))
    }

    /// The numeric type `T` of a place (§367 rules 2 and 6). A place with
    /// a type parameter of a numeric constraint gives a literal no width
    /// (§143), so it is not such a place.
    pub(super) fn numeric_place(&self, ctx: Option<&Type>) -> Option<Type> {
        let ctx = ctx?;
        let place = self.apparent_type(ctx);
        (place.is_numeric()
            && place != Type::GenericNumber
            && !self.instance_restriction(super::opaque::InstanceRestriction::SizedNumeric, ctx))
        .then_some(place)
    }

    /// How firmly `expr` holds its type where operands give each other a
    /// place (§367 rule 2a). A literal form holds the strength of the
    /// strongest name in it: a name that stands for a numeric literal
    /// (§364 rule 4a, §367 rule 2) gives [`PlaceStrength::Name`]. A literal
    /// form with no name is [`PlaceStrength::Literal`]: a numeric literal
    /// (C4), a string literal in a Q32 alias place, and an operation of
    /// §367 rule 6 on such operands.
    pub(super) fn place_strength(&self, expr: &ast::Expression, fx: &FnCtx) -> PlaceStrength {
        if super::expr::literalish(expr) {
            return PlaceStrength::Literal;
        }
        self.numeric_literal_strength(expr, fx)
            .unwrap_or(PlaceStrength::Typed)
    }

    /// The strength of a numeric literal form of §367 rule 6: a numeric
    /// literal, a name that stands for one, and the operations of the rule
    /// on such operands, in parentheses or not. Each other form is `None`.
    fn numeric_literal_strength(
        &self,
        expr: &ast::Expression,
        fx: &FnCtx,
    ) -> Option<PlaceStrength> {
        use ast::BinaryOperator as B;
        match super::expr::unparen_expr(expr) {
            ast::Expression::NumericLiteral(_) => Some(PlaceStrength::Literal),
            ast::Expression::Identifier(_) => {
                self.literal_name(expr, fx).map(|_| PlaceStrength::Name)
            }
            ast::Expression::UnaryExpression(unary)
                if matches!(
                    unary.operator,
                    ast::UnaryOperator::UnaryNegation | ast::UnaryOperator::BitwiseNot
                ) =>
            {
                self.numeric_literal_strength(&unary.argument, fx)
            }
            ast::Expression::BinaryExpression(binary)
                if matches!(
                    binary.operator,
                    B::Addition
                        | B::Subtraction
                        | B::Multiplication
                        | B::Division
                        | B::Remainder
                        | B::BitwiseOR
                        | B::BitwiseAnd
                        | B::BitwiseXOR
                        | B::ShiftLeft
                        | B::ShiftRight
                        | B::ShiftRightZeroFill
                ) =>
            {
                let left = self.numeric_literal_strength(&binary.left, fx)?;
                let right = self.numeric_literal_strength(&binary.right, fx)?;
                Some(left.max(right))
            }
            _ => None,
        }
    }

    /// Rejects an equality test of a mirror constant with a different
    /// constant value (§364 rule 7): `tsc` gives TS2367. One operand is a
    /// direct reference to a constant. The other operand is a direct
    /// reference to a constant, or an integer literal.
    pub(super) fn check_mirror_constant_equality(
        &mut self,
        binary: &ast::BinaryExpression,
        fx: &FnCtx,
    ) {
        if !matches!(
            binary.operator,
            ast::BinaryOperator::StrictEquality
                | ast::BinaryOperator::StrictInequality
                | ast::BinaryOperator::Equality
                | ast::BinaryOperator::Inequality
        ) {
            return;
        }
        let left = self.equality_operand(&binary.left, fx);
        let right = self.equality_operand(&binary.right, fx);
        let (Some(left), Some(right)) = (left, right) else {
            return;
        };
        if left.value == right.value || (left.name.is_none() && right.name.is_none()) {
            return;
        }
        let message = format!(
            "comparison of {} and {} with different values {} and {}",
            left.spelling(),
            right.spelling(),
            left.value,
            right.value
        );
        let pos = self.pos(oxc_span::GetSpan::span(binary));
        self.reject_subset(RejectionSite::DisjointMirrorConstantEquality, message, pos);
    }

    /// An operand of §364 rule 7: a direct reference to a mirror constant,
    /// or an integer literal with a `-` before it or not.
    fn equality_operand(&self, expr: &ast::Expression, fx: &FnCtx) -> Option<EqualityOperand> {
        if let Some(constant) = self.placed_mirror_constant(expr, fx) {
            let name = super::expr::unparen_expr(expr)
                .get_identifier_reference()
                .map(|id| id.name.to_string());
            return Some(EqualityOperand {
                name,
                value: constant.value,
            });
        }
        let (number, negate) = match super::expr::unparen_expr(expr) {
            ast::Expression::NumericLiteral(number) => (number, false),
            ast::Expression::UnaryExpression(unary)
                if unary.operator == ast::UnaryOperator::UnaryNegation =>
            {
                let ast::Expression::NumericLiteral(number) =
                    super::expr::unparen_expr(&unary.argument)
                else {
                    return None;
                };
                (number, true)
            }
            _ => return None,
        };
        let value = super::parse_integer_spelling(number.raw.as_deref()?, negate)?;
        Some(EqualityOperand { name: None, value })
    }
}

/// One operand of an equality test that §364 rule 7 reads.
struct EqualityOperand {
    /// The name of a mirror constant, or `None` for an integer literal.
    name: Option<String>,
    /// The exact value.
    value: i128,
}

impl EqualityOperand {
    /// The operand as a diagnostic names it.
    fn spelling(&self) -> String {
        match &self.name {
            Some(name) => format!("mirror constant `{name}`"),
            None => "an integer literal".to_string(),
        }
    }
}
