//! Annotation identities permitted by §455.1 rule 10.
use oxc_ast::{ast, AstKind};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};
use std::collections::{HashMap, HashSet};

type RecordedPositions = (HashSet<Span>, HashMap<Span, (String, Span)>);

pub(super) fn collect(program: &ast::Program<'_>) -> RecordedPositions {
    struct Positions {
        mirror_depth: usize,
        spans: HashSet<Span>,
        optional: HashMap<Span, (String, Span)>,
    }
    impl Positions {
        fn annotation(&mut self, annotation: Option<&ast::TSTypeAnnotation<'_>>) {
            if let Some(annotation) = annotation {
                let mut ty = &annotation.type_annotation;
                loop {
                    self.spans.insert(ty.span());
                    if let ast::TSType::TSParenthesizedType(parenthesized) = ty {
                        ty = &parenthesized.type_annotation;
                    } else {
                        break;
                    }
                }
            }
        }
        fn function(&mut self, function: &ast::Function<'_>) {
            if function.declare {
                return;
            }
            self.parameters(&function.params);
            if !function.r#async && !function.generator {
                self.annotation(function.return_type.as_deref());
            }
        }
        fn parameters(&mut self, params: &ast::FormalParameters<'_>) {
            for parameter in &params.items {
                if parameter.optional {
                    if let (ast::BindingPattern::BindingIdentifier(binding), Some(annotation)) =
                        (&parameter.pattern, &parameter.type_annotation)
                    {
                        let mut ty = &annotation.type_annotation;
                        while let ast::TSType::TSParenthesizedType(p) = ty {
                            ty = &p.type_annotation;
                        }
                        if let ast::TSType::TSUnionType(union) = ty {
                            if has_undefined(ty)
                                && union.types.len() == 2
                                && !union
                                    .types
                                    .iter()
                                    .any(|t| matches!(t, ast::TSType::TSNullKeyword(_)))
                            {
                                if let Some(base) = union
                                    .types
                                    .iter()
                                    .find(|ty| !matches!(ty, ast::TSType::TSUndefinedKeyword(_)))
                                {
                                    self.optional.insert(
                                        annotation.type_annotation.span(),
                                        (binding.name.to_string(), base.span()),
                                    );
                                }
                            }
                        }
                    }
                }
                if !parameter.optional && parameter.initializer.is_none() {
                    self.annotation(parameter.type_annotation.as_deref());
                }
            }
        }
    }
    impl<'a> Visit<'a> for Positions {
        fn enter_node(&mut self, kind: AstKind<'a>) {
            if matches!(kind, AstKind::Class(class) if class.declare) {
                self.mirror_depth += 1;
            }
            if self.mirror_depth != 0 {
                return;
            }
            match kind {
                AstKind::Function(function)
                    if function.r#type == ast::FunctionType::FunctionDeclaration =>
                {
                    self.function(function)
                }
                AstKind::MethodDefinition(method)
                    if matches!(
                        method.kind,
                        ast::MethodDefinitionKind::Method | ast::MethodDefinitionKind::Constructor
                    ) =>
                {
                    self.function(&method.value)
                }
                AstKind::TSMethodSignature(method)
                    if method.kind == ast::TSMethodSignatureKind::Method =>
                {
                    self.parameters(&method.params);
                    self.annotation(method.return_type.as_deref());
                }
                AstKind::PropertyDefinition(field) => {
                    self.annotation(field.type_annotation.as_deref())
                }
                AstKind::VariableDeclarator(variable) => {
                    self.annotation(variable.type_annotation.as_deref());
                }
                _ => {}
            }
        }
        fn leave_node(&mut self, kind: AstKind<'a>) {
            if matches!(kind, AstKind::Class(class) if class.declare) {
                self.mirror_depth -= 1;
            }
        }
    }
    let mut positions = Positions {
        mirror_depth: 0,
        spans: HashSet::new(),
        optional: HashMap::new(),
    };
    positions.visit_program(program);
    (positions.spans, positions.optional)
}

/// The declared top-level spelling, independent of substitutions (§455.1 rule 5a).
pub(super) fn has_undefined(ty: &ast::TSType<'_>) -> bool {
    match ty {
        ast::TSType::TSParenthesizedType(parenthesized) => {
            has_undefined(&parenthesized.type_annotation)
        }
        ast::TSType::TSUnionType(union) => union
            .types
            .iter()
            .any(|member| matches!(member, ast::TSType::TSUndefinedKeyword(_))),
        _ => false,
    }
}
