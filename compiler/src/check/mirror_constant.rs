//! Mirror constants: the form `declare const X: T & V;` with an integer or
//! a float `T` (compiler.md §364, §368), and the names that stand for a numeric literal: a mirror
//! constant and a numeric literal `const` (§364 rule 4a, §367 rule 1).

use super::constant_value::{constant_operation_value, ConstantOperation, ConstantValue};
use super::expr::literal::PlacedNumber;
use super::initializer::TypeState;
use super::rejection::RejectionSite;
use super::{Checker, FnCtx, GlobalSig, ScopeItem};
use crate::diag::Pos;
use crate::hir::{self, BinOp, UnOp};
use crate::types::Type;
use oxc_ast::ast;
use std::collections::{HashMap, HashSet};

/// A name that stands for a numeric literal (compiler.md §364 rule 4a,
/// §367 rule 1). A reference takes the type that its place gives the
/// literal of its value.
#[derive(Debug, Clone)]
pub(super) enum LiteralName<'c> {
    /// A typed mirror constant.
    Mirror(&'c MirrorConstant),
    /// A numeric literal `const`: the literal of its value.
    Const(LiteralConst),
}

/// A numeric literal `const` (compiler.md §367 rule 1, §370 rule 1): the
/// literal of its value and the type of the declaration.
#[derive(Debug, Clone)]
pub(super) struct LiteralConst {
    /// The literal of the value.
    pub number: PlacedNumber,
    /// The type of the declaration (§370 rule 2).
    pub ty: Type,
}

impl LiteralName<'_> {
    /// The type of a reference where the place gives a literal no type:
    /// `T` for a mirror constant, and the type of the declaration for a
    /// numeric literal `const` (§364 rule 4, §367 rule 2).
    pub(super) fn declared_type(&self) -> Option<Type> {
        match self {
            LiteralName::Mirror(constant) => constant.ty.clone(),
            LiteralName::Const(constant) => Some(constant.ty.clone()),
        }
    }

    /// The literal of the value of the name.
    pub(super) fn number(&self) -> PlacedNumber {
        match self {
            LiteralName::Mirror(constant) => constant.number(),
            LiteralName::Const(constant) => constant.number.clone(),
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

/// The numeric literal `const` of the initializer `init` of a `const` with
/// no type annotation (§367 rule 1, §370 rule 1): a numeric literal, a `-`
/// before a numeric literal, the name of a numeric literal `const`, or an
/// operation of §367 rule 6 on such operands and on mirror constants.
/// `name` gives the name that stands for a literal, and `apparent` gives
/// the apparent type of a declared type.
pub(super) fn numeric_literal_initializer<'c>(
    init: &ast::Expression,
    apparent: impl Fn(&Type) -> Type,
    mut name: impl FnMut(&str) -> Option<LiteralName<'c>>,
) -> Option<LiteralConst> {
    let expr = super::expr::unparen_expr(init);
    if let Some(number) = literal_leaf(expr) {
        let ty = number.default_type();
        return Some(LiteralConst { number, ty });
    }
    if let ast::Expression::Identifier(id) = expr {
        return match name(id.name.as_str())? {
            LiteralName::Const(constant) => Some(constant),
            LiteralName::Mirror(_) => None,
        };
    }
    let tree = OperandTree::of(expr, &mut name)?;
    let ty = tree.declaration_type()?;
    let value = tree.value(&apparent(&ty))?;
    let number = match value {
        ConstantValue::Integer(value) => PlacedNumber {
            spelling: value.to_string(),
            value: value as f64,
            fractional: false,
            exact: Some(Some(value)),
        },
        // §370 rule 6: a float value that is not finite is no value.
        ConstantValue::Float(value) if value.is_finite() => PlacedNumber {
            spelling: value.to_string(),
            value,
            fractional: true,
            exact: Some(None),
        },
        _ => return None,
    };
    Some(LiteralConst { number, ty })
}

/// The names that `expr` reads in the places of an operand of §370 rule 1.
fn operand_names<'e>(expr: &'e ast::Expression, names: &mut Vec<&'e str>) {
    match super::expr::unparen_expr(expr) {
        ast::Expression::Identifier(id) => names.push(id.name.as_str()),
        ast::Expression::UnaryExpression(unary) => operand_names(&unary.argument, names),
        ast::Expression::BinaryExpression(binary) => {
            operand_names(&binary.left, names);
            operand_names(&binary.right, names);
        }
        _ => {}
    }
}

/// True if the initializer `init` is an operation of §370 rule 1, not a
/// form of §367 rule 1.
pub(super) fn is_operation_initializer(init: &ast::Expression) -> bool {
    let expr = super::expr::unparen_expr(init);
    literal_leaf(expr).is_none() && !matches!(expr, ast::Expression::Identifier(_))
}

/// A numeric literal, or a `-` before a numeric literal: the literal that
/// the checker folds (C4).
fn literal_leaf(expr: &ast::Expression) -> Option<PlacedNumber> {
    match expr {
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
        _ => None,
    }
}

/// The operands and the operations of an initializer of §370 rule 1.
enum OperandTree {
    /// A literal, or a name that stands for a literal with its declared
    /// type.
    Leaf(PlacedNumber, Option<Type>),
    /// A unary operation.
    Unary(UnOp, Box<OperandTree>),
    /// A binary operation.
    Binary(BinOp, Box<OperandTree>, Box<OperandTree>),
}

impl OperandTree {
    /// The tree of `expr`, or `None` if a part of it is not an operand of
    /// §370 rule 1 (rule 7).
    fn of<'c>(
        expr: &ast::Expression,
        name: &mut impl FnMut(&str) -> Option<LiteralName<'c>>,
    ) -> Option<Self> {
        use ast::BinaryOperator as B;
        let expr = super::expr::unparen_expr(expr);
        if let Some(number) = literal_leaf(expr) {
            return Some(OperandTree::Leaf(number, None));
        }
        match expr {
            ast::Expression::Identifier(id) => {
                let literal = name(id.name.as_str())?;
                let ty = literal.declared_type()?;
                Some(OperandTree::Leaf(literal.number(), Some(ty)))
            }
            ast::Expression::UnaryExpression(unary) => {
                let op = match unary.operator {
                    ast::UnaryOperator::UnaryNegation => UnOp::Neg,
                    ast::UnaryOperator::BitwiseNot => UnOp::BitNot,
                    _ => return None,
                };
                let operand = OperandTree::of(&unary.argument, name)?;
                Some(OperandTree::Unary(op, Box::new(operand)))
            }
            ast::Expression::BinaryExpression(binary) => {
                let op = match binary.operator {
                    B::Addition => BinOp::Add,
                    B::Subtraction => BinOp::Sub,
                    B::Multiplication => BinOp::Mul,
                    B::Division => BinOp::Div,
                    B::Remainder => BinOp::Rem,
                    B::BitwiseOR => BinOp::BitOr,
                    B::BitwiseAnd => BinOp::BitAnd,
                    B::BitwiseXOR => BinOp::BitXor,
                    B::ShiftLeft => BinOp::Shl,
                    B::ShiftRight => BinOp::Shr,
                    B::ShiftRightZeroFill => BinOp::UShr,
                    _ => return None,
                };
                let left = OperandTree::of(&binary.left, name)?;
                let right = OperandTree::of(&binary.right, name)?;
                Some(OperandTree::Binary(op, Box::new(left), Box::new(right)))
            }
            _ => None,
        }
    }

    /// The type of the declaration (§367 rule 2a). A name has the type of
    /// its declaration, and each literal takes its place from it. Two
    /// names with different declared types give each other no place, so
    /// the operation has a diagnostic. With no name, the operand that the
    /// checker checks first decides: the leftmost literal.
    fn declaration_type(&self) -> Option<Type> {
        let mut named: Option<Type> = None;
        let mut leftmost: Option<Type> = None;
        let mut agree = true;
        self.visit_leaves(&mut |number, declared| {
            if leftmost.is_none() {
                leftmost = Some(number.default_type());
            }
            if let Some(declared) = declared {
                match &named {
                    Some(ty) if ty != declared => agree = false,
                    Some(_) => {}
                    None => named = Some(declared.clone()),
                }
            }
        });
        if !agree {
            return None;
        }
        named.or(leftmost)
    }

    fn visit_leaves(&self, visit: &mut impl FnMut(&PlacedNumber, Option<&Type>)) {
        match self {
            OperandTree::Leaf(number, declared) => visit(number, declared.as_ref()),
            OperandTree::Unary(_, operand) => operand.visit_leaves(visit),
            OperandTree::Binary(_, left, right) => {
                left.visit_leaves(visit);
                right.visit_leaves(visit);
            }
        }
    }

    /// The value in the apparent type `ty` (§370 rule 3). Each operand has
    /// the type `ty`. A literal that is not a value of `ty` has the
    /// diagnostic of its place, so it gives no value (rule 6).
    fn value(&self, ty: &Type) -> Option<ConstantValue> {
        match self {
            OperandTree::Leaf(number, _) => leaf_value(number, ty),
            OperandTree::Unary(op, operand) => {
                constant_operation_value(ty, ConstantOperation::Unary(*op, operand.value(ty)?))
            }
            OperandTree::Binary(op, left, right) => constant_operation_value(
                ty,
                ConstantOperation::Binary(*op, left.value(ty)?, right.value(ty)?),
            ),
        }
    }
}

/// The value of the literal `number` in the place of the apparent type
/// `ty`, as the checker reads it there (C4, §56.1).
fn leaf_value(number: &PlacedNumber, ty: &Type) -> Option<ConstantValue> {
    match ty {
        Type::F32 => Some(ConstantValue::Float(f64::from(number.value as f32))),
        Type::F64 => Some(ConstantValue::Float(number.value)),
        _ => {
            let (lo, hi) = ty.int_bounds()?;
            if number.fractional {
                return None;
            }
            let value = number.exact.flatten()?;
            (value >= lo && value <= hi).then_some(ConstantValue::Integer(value))
        }
    }
}

/// The value and the type of a mirror constant.
#[derive(Debug, Clone)]
pub(crate) struct MirrorConstant {
    /// The literal of the value: an integer literal for an integer `T`, and
    /// a float literal with the value of the scalar of `T` for an `f32` or
    /// an `f64` `T` (compiler.md §364 rule 2, §368 rule 2).
    pub(super) number: PlacedNumber,
    /// The declared type, or `None` after a diagnostic at the name.
    pub ty: Option<Type>,
}

impl MirrorConstant {
    /// The literal of the value (§364 rule 4, §368 rule 4).
    pub(super) fn number(&self) -> PlacedNumber {
        self.number.clone()
    }

    /// The integer literal of `value`.
    fn integer(value: i128, ty: Option<Type>) -> Self {
        MirrorConstant {
            number: PlacedNumber {
                spelling: value.to_string(),
                value: value as f64,
                fractional: false,
                exact: Some(Some(value)),
            },
            ty,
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

/// The numeric literal of a literal type `V`, with a `-` before it for a
/// negative value: the literal and the sign.
fn numeric_literal_type<'b>(ty: &'b ast::TSType) -> Option<(&'b ast::NumericLiteral<'b>, bool)> {
    let ast::TSType::TSLiteralType(literal) = ty else {
        return None;
    };
    match &literal.literal {
        ast::TSLiteral::NumericLiteral(number) => Some((number, false)),
        ast::TSLiteral::UnaryExpression(unary)
            if unary.operator == ast::UnaryOperator::UnaryNegation =>
        {
            let ast::Expression::NumericLiteral(number) = &unary.argument else {
                return None;
            };
            Some((number, true))
        }
        _ => None,
    }
}

/// The exact value of an integer literal type `V` (§364 rule 2). The
/// reader is the one reader of an integer spelling (§72 rule 1), so a
/// fraction or an exponent gives `None`.
fn integer_literal_type(ty: &ast::TSType) -> Option<i128> {
    let (number, negate) = numeric_literal_type(ty)?;
    super::parse_integer_spelling(number.raw.as_deref()?, negate)
}

/// The value of the numeric literal `raw` read as a literal of `f32` or
/// `f64`: the nearest value of the type (§368 rule 2). An integer spelling
/// is read exactly first, so a hexadecimal spelling has its value too.
fn float_literal_value(raw: &str, negate: bool, single: bool) -> Option<f64> {
    if let Some(integer) = super::parse_integer_spelling(raw, negate) {
        // `-0` is the negative zero, as the C value `-0.0` is.
        if integer == 0 && negate {
            return Some(-0.0);
        }
        return Some(if single {
            f64::from(integer as f32)
        } else {
            integer as f64
        });
    }
    let digits: String = raw.chars().filter(|c| *c != '_').collect();
    let text = if negate { format!("-{digits}") } else { digits };
    if single {
        text.parse::<f32>().ok().map(f64::from)
    } else {
        text.parse::<f64>().ok()
    }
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
        let ty = checked
            .as_ref()
            .and_then(|constant| constant.ty.clone())
            .unwrap_or(Type::Error);
        self.ambient_int_consts.insert(
            symbol.clone(),
            checked.unwrap_or_else(|| MirrorConstant::integer(0, None)),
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
    ) -> Option<MirrorConstant> {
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
        let apparent = self.apparent_type(&ty);
        if matches!(apparent, Type::Error) {
            return None;
        }
        if matches!(apparent, Type::F32 | Type::F64) {
            return self.float_mirror_constant(name, ty, apparent == Type::F32, literal, pos);
        }
        let Some((lo, hi)) = apparent.int_bounds() else {
            let type_name = self.type_name(&ty);
            self.reject_mirror_constant(
                format!(
                    "mirror constant `{name}` has the type `{type_name}`; the form is \
                     `declare const X: T & V;` with a sized integer type, `f32`, or `f64` as \
                     `T`, or an alias of one"
                ),
                pos,
            );
            return None;
        };
        let Some(value) = integer_literal_type(literal) else {
            self.reject_mirror_constant(
                format!(
                    "the value of mirror constant `{name}` is not an integer literal; the form \
                     is `declare const X: T & V;` with an integer literal `V` for an integer \
                     type `T`"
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
        Some(MirrorConstant::integer(value, Some(ty)))
    }

    /// The constant of an `f32` or an `f64` `T` (§368 rules 1 and 2). The
    /// value is `V` read as a literal of the scalar of `T`. It is a float
    /// literal at each place, also for an integer spelling (rule 4).
    fn float_mirror_constant(
        &mut self,
        name: &str,
        ty: Type,
        single: bool,
        literal: &ast::TSType,
        pos: Pos,
    ) -> Option<MirrorConstant> {
        let read = numeric_literal_type(literal).and_then(|(number, negate)| {
            let raw = number.raw.as_deref()?;
            let value = float_literal_value(raw, negate, single)?;
            let spelling = if negate {
                format!("-{raw}")
            } else {
                raw.to_string()
            };
            Some((spelling, value))
        });
        let Some((spelling, value)) = read else {
            self.reject_mirror_constant(
                format!(
                    "the value of mirror constant `{name}` is not a numeric literal; the form \
                     is `declare const X: T & V;` with a numeric literal `V`"
                ),
                pos,
            );
            return None;
        };
        if !value.is_finite() {
            let type_name = self.type_name(&ty);
            self.reject_mirror_constant(
                format!(
                    "mirror constant `{name}` has the value {spelling}, which is not a finite \
                     value of `{type_name}`; the form is `declare const X: T & V;` with a value \
                     `V` of `T`"
                ),
                pos,
            );
            return None;
        }
        Some(MirrorConstant {
            number: PlacedNumber {
                spelling,
                value,
                fractional: true,
                exact: Some(None),
            },
            ty: Some(ty),
        })
    }

    fn reject_mirror_constant(&mut self, message: String, pos: Pos) {
        self.reject_subset(RejectionSite::MirrorVariableForm, message, pos);
    }

    /// A reference to a mirror constant. A typed constant takes the type
    /// that the place gives the literal of its value, and the type `T`
    /// where a literal takes `i32` or `f64` (§364 rules 4 and 5, §368 rule
    /// 4). It is a numeric constant in HIR, so no tier has a global for it
    /// (§364 rule 6, §368 rule 5).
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
        self.global_numeric_literal(&symbol).map(LiteralName::Const)
    }

    /// The module numeric literal `const` `symbol` (§367 rule 1, §370 rule
    /// 1). An import and a re-export bind the symbol of the declaration, so
    /// each reaches the literal. A mirror constant is not a numeric literal
    /// `const`.
    ///
    /// The evaluation visits the declarations in an explicit order, with
    /// each operand before the `const` that names it, so the depth of a
    /// chain uses no stack. Each `const` is evaluated one time: after
    /// signature resolution the value, also "no value", goes into
    /// [`Checker::literal_const_memo`], so the cost of a reference does not
    /// depend on the count of paths to an operand. A `const` in a cycle has
    /// no value.
    pub(super) fn global_numeric_literal(&self, symbol: &str) -> Option<LiteralConst> {
        if let Some(value) = self.literal_const_memo.borrow().get(symbol) {
            return value.clone();
        }
        let mut values: HashMap<String, Option<LiteralConst>> = HashMap::new();
        let mut active: HashSet<String> = HashSet::new();
        let mut stack = vec![(symbol.to_string(), false)];
        while let Some((current, expanded)) = stack.pop() {
            if values.contains_key(&current)
                || self.literal_const_memo.borrow().contains_key(&current)
            {
                continue;
            }
            if expanded {
                let value = self.global_numeric_literal_initializer(&current, &values);
                active.remove(&current);
                values.insert(current, value);
                continue;
            }
            // An active `const` is on the path to `current`: a cycle.
            if !active.insert(current.clone()) {
                continue;
            }
            let operands = self.global_literal_operands(&current);
            stack.push((current, true));
            for operand in operands {
                if !active.contains(&operand) && !values.contains_key(&operand) {
                    stack.push((operand, false));
                }
            }
        }
        let value = values.get(symbol).cloned().flatten();
        // Before signature resolution a declaration can still be absent,
        // so no value is kept.
        if self.signatures_resolved {
            self.literal_const_memo.borrow_mut().extend(values);
        }
        value
    }

    /// The global symbol that the name `name` binds in the file `file`, and
    /// true if it is a mirror constant.
    fn global_operand_symbol(&self, file: usize, name: &str) -> Option<(&str, bool)> {
        let binding = self
            .file_scopes
            .get(file)
            .and_then(|scope| scope.get(name))
            .or_else(|| self.ambient_scope.get(name))?;
        if binding.type_only {
            return None;
        }
        let ScopeItem::Global(symbol) = &binding.item else {
            return None;
        };
        Some((symbol, self.ambient_int_consts.contains_key(symbol)))
    }

    /// The module `const` declarations that the initializer of `symbol`
    /// names as operands of §370 rule 1.
    fn global_literal_operands(&self, symbol: &str) -> Vec<String> {
        let Some(sig) = self.global_sigs.get(symbol) else {
            return Vec::new();
        };
        let Some(init) = sig
            .initializer
            .as_ref()
            .filter(|_| !sig.mutable && !sig.annotated)
        else {
            return Vec::new();
        };
        let mut names = Vec::new();
        operand_names(&init.expression, &mut names);
        names
            .into_iter()
            .filter_map(|name| {
                let (next, mirror) = self.global_operand_symbol(init.file, name)?;
                (!mirror).then(|| next.to_string())
            })
            .collect()
    }

    /// The value of the initializer of the module `const` `symbol`. Each
    /// module `const` that it names has its value in `values` or in the
    /// memo. A `const` with neither is on a cycle, so it has no value.
    fn global_numeric_literal_initializer(
        &self,
        symbol: &str,
        values: &HashMap<String, Option<LiteralConst>>,
    ) -> Option<LiteralConst> {
        if self.ambient_int_consts.contains_key(symbol) {
            return None;
        }
        let sig = self.global_sigs.get(symbol)?;
        if sig.mutable || sig.annotated {
            return None;
        }
        let init = sig.initializer.as_ref()?;
        numeric_literal_initializer(
            &init.expression,
            |ty| self.apparent_type(ty),
            |name| {
                let (next, mirror) = self.global_operand_symbol(init.file, name)?;
                if mirror {
                    let constant = self.ambient_int_consts.get(next)?;
                    return constant
                        .ty
                        .is_some()
                        .then_some(LiteralName::Mirror(constant));
                }
                let value = match values.get(next) {
                    Some(value) => value.clone(),
                    None => self
                        .literal_const_memo
                        .borrow()
                        .get(next)
                        .cloned()
                        .flatten(),
                };
                value.map(LiteralName::Const)
            },
        )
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
    /// 2 and 3, §370 rule 4). Otherwise it is `None`, and the reference is a read of
    /// the binding.
    pub(super) fn numeric_literal_reference(
        &mut self,
        constant: LiteralConst,
        ctx: Option<&Type>,
        pos: Pos,
    ) -> Option<hir::Expr> {
        let place = self.numeric_place(ctx)?;
        if place == self.apparent_type(&constant.ty) {
            return None;
        }
        Some(self.number_at_place(constant.number, constant.ty, ctx, pos))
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
        if left.name.is_none() && right.name.is_none() {
            return;
        }
        let equal = match (left.value, right.value) {
            (OperandValue::Exact(left), OperandValue::Exact(right)) => left == right,
            // A float literal in the place of an integer constant has the
            // diagnostic of that place, so the test adds none.
            (OperandValue::Exact(_), OperandValue::Number(_)) if !right.float_constant => true,
            (OperandValue::Number(_), OperandValue::Exact(_)) if !left.float_constant => true,
            (left, right) => left.number() == right.number(),
        };
        if equal {
            return;
        }
        let message = format!(
            "comparison of {} and {} with different values {} and {}",
            left.spelling(),
            right.spelling(),
            left.text,
            right.text
        );
        let pos = self.pos(oxc_span::GetSpan::span(binary));
        self.reject_subset(RejectionSite::DisjointMirrorConstantEquality, message, pos);
    }

    /// An operand of §364 rule 7: a direct reference to a mirror constant,
    /// or a numeric literal with a `-` before it or not. A float operand has
    /// the value that `tsc` gives its literal type: the `f64` value of its
    /// spelling (§368 rule 6).
    fn equality_operand(&self, expr: &ast::Expression, fx: &FnCtx) -> Option<EqualityOperand> {
        if let Some(constant) = self.placed_mirror_constant(expr, fx) {
            let name = super::expr::unparen_expr(expr)
                .get_identifier_reference()
                .map(|id| id.name.to_string());
            let number = &constant.number;
            let value = match number.exact {
                Some(Some(value)) if !number.fractional => OperandValue::Exact(value),
                _ => {
                    let (raw, negate) = match number.spelling.strip_prefix('-') {
                        Some(raw) => (raw, true),
                        None => (number.spelling.as_str(), false),
                    };
                    OperandValue::Number(float_literal_value(raw, negate, false)?)
                }
            };
            return Some(EqualityOperand {
                name,
                float_constant: number.fractional,
                text: number.spelling.clone(),
                value,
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
        let raw = number.raw.as_deref()?;
        if let Some(value) = super::parse_integer_spelling(raw, negate) {
            return Some(EqualityOperand {
                name: None,
                float_constant: false,
                text: value.to_string(),
                value: OperandValue::Exact(value),
            });
        }
        let value = if negate { -number.value } else { number.value };
        Some(EqualityOperand {
            name: None,
            float_constant: false,
            text: if negate {
                format!("-{raw}")
            } else {
                raw.to_string()
            },
            value: OperandValue::Number(value),
        })
    }
}

/// The value of an operand of §364 rule 7.
#[derive(Debug, Clone, Copy)]
enum OperandValue {
    /// The exact value of an integer literal or of an integer constant.
    Exact(i128),
    /// The `f64` value of a float literal or of a float constant.
    Number(f64),
}

impl OperandValue {
    /// The value as `tsc` reads a numeric literal type.
    fn number(self) -> f64 {
        match self {
            OperandValue::Exact(value) => value as f64,
            OperandValue::Number(value) => value,
        }
    }
}

/// One operand of an equality test that §364 rule 7 reads.
struct EqualityOperand {
    /// The name of a mirror constant, or `None` for a literal.
    name: Option<String>,
    /// True for a mirror constant of an `f32` or an `f64` type.
    float_constant: bool,
    /// The value as the diagnostic names it.
    text: String,
    /// The value.
    value: OperandValue,
}

impl EqualityOperand {
    /// The operand as a diagnostic names it.
    fn spelling(&self) -> String {
        match (&self.name, self.value) {
            (Some(name), _) => format!("mirror constant `{name}`"),
            (None, OperandValue::Exact(_)) => "an integer literal".to_string(),
            (None, OperandValue::Number(_)) => "a numeric literal".to_string(),
        }
    }
}
