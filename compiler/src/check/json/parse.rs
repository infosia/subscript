//! Checks JSON parse calls (§426).
use super::*;

impl<'p> Checker<'p> {
    pub(super) fn check_json_parse(
        &mut self,
        call: &ast::CallExpression,
        ctx: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        member_pos: Pos,
    ) -> hir::Expr {
        if let Some(spread) = call.arguments.iter().find_map(|argument| match argument {
            ast::Argument::SpreadElement(spread) => Some(spread.span),
            _ => None,
        }) {
            let spread_pos = self.pos(spread);
            self.reject_subset(
                RejectionSite::JsonParseSpread,
                "spread arguments require variadic parameters, which the language does not have",
                spread_pos.clone(),
            );
            return self.err_expr(spread_pos);
        }

        if call.arguments.len() != 1 {
            self.reject_subset(
                if call.arguments.len() == 2 {
                    RejectionSite::JsonParseReviver
                } else {
                    RejectionSite::JsonParseCount
                },
                format!(
                    "`JSON.parse` expects exactly 1 argument, got {}",
                    call.arguments.len()
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        // `spelling` is the target as the source spells it (§115.7 rule 5).
        let (target, spelling) = if let Some(type_args) = &call.type_arguments {
            if type_args.params.len() != 1 {
                self.reject_subset(
                    RejectionSite::JsonParseTypeCount,
                    "`JSON.parse<T>` takes exactly one type argument",
                    member_pos.clone(),
                );
                return self.err_expr(pos);
            }
            let saved = self.in_json_argument;
            self.in_json_argument = true;
            let target = self.resolve_type(&type_args.params[0]);
            self.in_json_argument = saved;
            let spelling = self.prog.snippet(type_args.params[0].span());
            (target, spelling)
        } else if let Some(target) = ctx {
            (target.clone(), None)
        } else {
            self.reject_subset(
                RejectionSite::JsonParseTarget,
                "`JSON.parse` requires a target type; use `JSON.parse<T>(text)` \
                 or a contextual type (Q28)",
                member_pos,
            );
            return self.err_expr(pos);
        };
        let spelling = spelling.unwrap_or_else(|| self.type_name(&target));
        if self.apparent_type(&(target)) == Type::Error {
            return self.err_expr(pos);
        }
        let mut text = self.check_expr(
            argument_expression(&call.arguments[0]),
            Some(&Type::Str),
            fx,
        );
        self.require_expr_assignable(&mut text, &Type::Str, fx, "`JSON.parse` text");
        if self.apparent_type(&(text.ty)) == Type::Error {
            return self.err_expr(pos);
        }

        if self.instance_restriction(
            crate::check::opaque::InstanceRestriction::JsonSerializability,
            &target,
        ) {
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Null,
                ty: target,
                pos,
            };
        }
        let field_diagnostics = self.diags.len();
        if let Some(message) = self.json_parse_undefined(&target) {
            self.reject_with_example(
                RejectionSite::UndefinedSpellingOutsideValue,
                message,
                member_pos,
                &crate::check::rejection::emission::PARSE_UNDEFINED,
            );
            return self.err_expr(pos);
        }
        if self.diags.len() != field_diagnostics {
            return self.err_expr(pos);
        }
        let holds_error = self.type_holds_error(&target);
        if self.diags.len() != field_diagnostics {
            return self.err_expr(pos);
        }
        if holds_error {
            self.reject_json_error_type("JSON.parse", &target, member_pos);
            return self.err_expr(pos);
        }
        // §206.1 rule 5: a document has no key that sets a private name.
        if let Some((class, field)) = self.json_private_name(&target) {
            self.reject_subset(
                RejectionSite::JsonParsePrivateName,
                format!("`JSON.parse` cannot set the private name `{field}` of `{class}`"),
                member_pos,
            );
            return self.err_expr(pos);
        }
        if self.json_type_contains_date(&target) {
            let rejection = crate::ambient::json_parse_date_rejection();
            let actual = if self.apparent_type(&(target)) == Type::Date {
                "JSON.parse<Date>"
            } else {
                "JSON.parse target containing Date"
            };
            self.emit_api_rejection(rejection, actual, member_pos);
            return self.err_expr(pos);
        }
        let serializable = self.json_serializable(&target);
        if self.diags.len() != field_diagnostics {
            return self.err_expr(pos);
        }
        if !serializable {
            let name = self.type_name(&target);
            self.reject_subset(
                RejectionSite::JsonParseDomain,
                format!(
                    "`JSON.parse` cannot deserialize `{name}`; Q28 accepts sized numerics \
                     except f16, boolean, string, string-literal aliases, arrays, @ValueType values, reference \
                     classes, and `T | null`"
                ),
                member_pos,
            );
            return self.err_expr(pos);
        }

        let wrapper = match self.synthesize_json_parser(&target, &spelling) {
            Ok(wrapper) => wrapper,
            Err(detail) => {
                self.reject_subset(
                    detail.site,
                    format!("cannot generate `JSON.parse` helper: {detail}"),
                    member_pos,
                );
                return self.err_expr(pos);
            }
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Func(hir::Symbol::from_full_text(wrapper)),
                args: vec![text],
            },
            ty: target,
            pos,
        }
    }
}

impl Checker<'_> {
    /// Checks the resolved parse graph (§458.1 rule 4a).
    fn json_parse_undefined(&mut self, ty: &Type) -> Option<String> {
        fn visit(
            checker: &mut Checker<'_>,
            ty: &Type,
            seen: &mut HashSet<ClassId>,
        ) -> Option<String> {
            let ty = checker.apparent_type(ty);
            if let Type::Class(id) = &ty {
                if !seen.insert(*id) {
                    return None;
                }
                let class = checker.classes[id.0].name.clone();
                let fields = crate::check::initializer::field_inputs(&checker.classes[id.0].fields);
                for field in fields {
                    let field_ty = checker.field_type(*id, &field);
                    let field_ty = checker.apparent_type(&field_ty);
                    if let Type::Nullable(inner, crate::types::Absence::Undefined) = &field_ty {
                        let name = checker.type_name(inner);
                        let inner = if matches!(checker.apparent_type(inner), Type::Func(..)) {
                            format!("({name})")
                        } else {
                            name
                        };
                        return Some(format!("class `{class}` has field `{}` of the `undefined` spelling: a `null` of the text is `null` in JavaScript, never `undefined`; use `{}: {inner} | null = null`", field.name, field.name));
                    }
                    if let Some(message) = visit(checker, &field_ty, seen) {
                        return Some(message);
                    }
                }
            }
            if ty.absence() == Some(crate::types::Absence::Undefined) {
                return Some("`JSON.parse` cannot produce JavaScript `undefined`: a `null` of the text is `null` in JavaScript, never `undefined`; use the `null` spelling, for example `A | null`".into());
            }
            ty.contained_types()
                .into_iter()
                .find_map(|inner| visit(checker, inner, seen))
        }
        visit(self, ty, &mut HashSet::new())
    }
}
