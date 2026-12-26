//! Reads declaration syntax and literal spellings (compiler.md §43, §50, and §56.1).
use super::*;

/// Reads either an ordinary argument or the expression of a spread argument.
pub(super) fn argument_expression<'s, 'a>(
    argument: &'s ast::Argument<'a>,
) -> &'s ast::Expression<'a> {
    match argument {
        ast::Argument::SpreadElement(spread) => &spread.argument,
        expression => expression.to_expression(),
    }
}

pub(super) fn array_element_expression<'s, 'a>(
    element: &'s ast::ArrayExpressionElement<'a>,
) -> Option<&'s ast::Expression<'a>> {
    match element {
        ast::ArrayExpressionElement::Elision(_) => None,
        ast::ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
        expression => Some(expression.to_expression()),
    }
}

/// The ordinary parameters, including the explicitly named `this` parameter (compiler.md §341 rule 5).
pub(super) fn function_parameters<'a>(
    function: &ast::Function<'_>,
    allocator: &'a oxc_allocator::Allocator,
) -> oxc_allocator::Vec<'a, ast::FormalParameter<'a>> {
    formal_parameters(function.this_param.as_deref(), &function.params, allocator)
}

pub(super) fn formal_parameters<'a>(
    this_param: Option<&ast::TSThisParameter<'_>>,
    source: &ast::FormalParameters<'_>,
    allocator: &'a oxc_allocator::Allocator,
) -> oxc_allocator::Vec<'a, ast::FormalParameter<'a>> {
    let builder = oxc_ast::builder::AstBuilder::new(allocator);
    let mut parameters = oxc_allocator::Vec::new_in(&allocator);
    if let Some(this) = this_param {
        parameters.push(ast::FormalParameter::new(
            this.span,
            oxc_allocator::Vec::new_in(&allocator),
            ast::BindingPattern::BindingIdentifier(ast::BindingIdentifier::boxed(
                this.this_span,
                "this",
                &builder,
            )),
            this.type_annotation.clone_in(allocator),
            None,
            false,
            None,
            false,
            false,
            &builder,
        ));
    }
    parameters.extend(
        source
            .items
            .iter()
            .map(|parameter| parameter.clone_in(allocator)),
    );
    parameters
}

pub(super) fn function_parameter_count(function: &ast::Function<'_>) -> usize {
    function.params.items.len()
        + usize::from(function.params.rest.is_some())
        + usize::from(function.this_param.is_some())
}

pub(super) fn module_decl<'b, 'a>(
    item: &'b ast::Statement<'a>,
) -> Option<&'b ast::Declaration<'a>> {
    match item {
        ast::Statement::ExportDeclaration(export) => Some(&export.declaration),
        item => item.as_declaration(),
    }
}

pub(super) fn parameter_name_from_pat<'b>(pat: &'b ast::BindingPattern<'_>) -> Option<&'b str> {
    match pat {
        ast::BindingPattern::BindingIdentifier(binding) => Some(binding.name.as_str()),
        ast::BindingPattern::AssignmentPattern(assign) => parameter_name_from_pat(&assign.left),
        _ => None,
    }
}

pub(super) fn type_reference_name<'b>(ty: Option<&'b ast::TSType<'_>>) -> Option<&'b str> {
    let ast::TSType::TSTypeReference(reference) = ty? else {
        return None;
    };
    let ast::TSTypeName::IdentifierReference(ident) = &reference.type_name else {
        return None;
    };
    Some(ident.name.as_str())
}

pub(super) fn is_dispose_method_key(key: &ast::PropertyKey<'_>) -> bool {
    let Some(expression) = key.as_expression() else {
        return false;
    };
    let mut expression = expression;
    while let ast::Expression::ParenthesizedExpression(paren) = expression {
        expression = &paren.expression;
    }
    let ast::Expression::StaticMemberExpression(member) = expression else {
        return false;
    };
    let ast::Expression::Identifier(symbol) = &member.object else {
        return false;
    };
    symbol.name == "Symbol" && member.property.name == "dispose"
}

/// The declaration-ordered string literal members of Q32.
pub(super) fn string_alias_members(ty: &ast::TSType<'_>) -> Option<Vec<String>> {
    let ast::TSType::TSUnionType(union) = ty else {
        return None;
    };
    if union.types.len() < 2 {
        return None;
    }
    union
        .types
        .iter()
        .map(|member| match member {
            ast::TSType::TSLiteralType(literal) => match &literal.literal {
                ast::TSLiteral::StringLiteral(value) => Some(value.value.to_string()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The object mapping in a wire-mapped alias (compiler.md §50).
pub(super) fn wire_alias_literal<'b, 'a>(
    ty: &'b ast::TSType<'a>,
) -> Option<&'b ast::TSTypeLiteral<'a>> {
    let ast::TSType::TSTypeReference(reference) = ty else {
        return None;
    };
    let ast::TSTypeName::IdentifierReference(name) = &reference.type_name else {
        return None;
    };
    if name.name != "CEnum" {
        return None;
    }
    let arguments = reference.type_arguments.as_ref()?;
    if arguments.params.len() != 1 {
        return None;
    }
    let ast::TSType::TSTypeLiteral(literal) = &arguments.params[0] else {
        return None;
    };
    Some(literal)
}

/// Reads one parser-accepted integer spelling exactly, applying the folded
/// unary sign before returning its mathematical value (§56.1).
pub(super) fn parse_integer_spelling(raw: &str, negate: bool) -> Option<i128> {
    let (radix, digits) =
        if let Some(digits) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
            (16, digits)
        } else if let Some(digits) = raw.strip_prefix("0b").or_else(|| raw.strip_prefix("0B")) {
            (2, digits)
        } else if let Some(digits) = raw.strip_prefix("0o").or_else(|| raw.strip_prefix("0O")) {
            (8, digits)
        } else {
            (10, raw)
        };
    let digits: String = digits.chars().filter(|c| *c != '_').collect();
    let magnitude = u128::from_str_radix(&digits, radix).ok()?;
    let magnitude = i128::try_from(magnitude).ok()?;
    if negate {
        magnitude.checked_neg()
    } else {
        Some(magnitude)
    }
}
