//! Resolves the four file-module forms before HIR construction.
use super::*;
use crate::hir::StandardHostOperation as Op;

pub(super) const FORMS: &str = "accepted forms: readFile(path: string, encoding: \"utf8\"): Promise<string>; readFile(path: string): Promise<u8[]>; writeFile(path: string, data: string): Promise<void>; writeFile(path: string, data: u8[]): Promise<void>";

impl<'p> Checker<'p> {
    pub(super) fn file_error(&self, site: RejectionSite, message: &str, pos: Pos) {
        self.diags.push(rejection::diagnostic(site, message, pos));
    }
    pub(super) fn check_file_call(
        &mut self,
        write: bool,
        call: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let invalid = call.type_arguments.is_some()
            || call.arguments.iter().any(|a| a.is_spread())
            || if write {
                call.arguments.len() != 2
            } else {
                !(1..=2).contains(&call.arguments.len())
            };
        if invalid {
            self.file_error(RejectionSite::FileModuleArguments, FORMS, pos.clone());
            return self.err_expr(pos);
        }
        let path = self.check_expr(
            argument_expression(&call.arguments[0]),
            Some(&Type::Str),
            fx,
        );
        let mut path = self.apparent_expr(path);
        // compiler.md §339 rule 4: the host receives the member string.
        self.convert_string_operand(
            &mut path,
            super::string_operand::StringOperand::Place(&Type::Str),
        );
        let site = match self.apparent_type(&path.ty) {
            Type::Str | Type::Error => None,
            Type::StringAlias(_) => Some(RejectionSite::FileModuleStringAlias),
            _ => Some(RejectionSite::FileModuleArguments),
        };
        if let Some(site) = site {
            self.file_error(site, FORMS, path.pos.clone());
            return self.err_expr(pos);
        }
        let mut args = vec![path];
        let op = if write {
            let byte_array = Type::Array(Box::new(Type::U8));
            let expected = matches!(
                argument_expression(&call.arguments[1]),
                ast::Expression::ArrayExpression(_)
            )
            .then_some(&byte_array);
            let data = self.check_expr(argument_expression(&call.arguments[1]), expected, fx);
            let data = self.apparent_expr(data);
            let op = match &data.ty {
                Type::Str => Op::WriteText,
                Type::Array(e) if self.apparent_type(e) == Type::U8 => Op::WriteBytes,
                Type::Error => return self.err_expr(pos),
                // tsc reads every number type as `number`, and accepts a
                // string-literal union alias as a string (rule 5a).
                Type::Array(e) if self.apparent_type(e).is_numeric() => {
                    self.file_error(
                        RejectionSite::FileModuleNumberArray,
                        FORMS,
                        data.pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                Type::StringAlias(_) => {
                    self.file_error(
                        RejectionSite::FileModuleStringAlias,
                        FORMS,
                        data.pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                _ => {
                    self.file_error(RejectionSite::FileModuleArguments, FORMS, data.pos.clone());
                    return self.err_expr(pos);
                }
            };
            args.push(data);
            op
        } else if call.arguments.len() == 1 {
            Op::ReadBytes
        } else {
            let encoding = argument_expression(&call.arguments[1]);
            let literal = self.literal_operand(encoding, fx);
            match encoding {
                _ if literal.as_ref().and_then(|value| value.as_string()) == Some("utf8") => {
                    self.check_expr(encoding, Some(&Type::Str), fx);
                }
                ast::Expression::NumericLiteral(_)
                | ast::Expression::StringLiteral(_)
                | ast::Expression::BooleanLiteral(_)
                | ast::Expression::NullLiteral(_)
                | ast::Expression::BigIntLiteral(_)
                | ast::Expression::RegExpLiteral(_)
                | ast::Expression::ObjectExpression(_) => {
                    self.file_error(
                        RejectionSite::FileModuleArguments,
                        FORMS,
                        self.pos(encoding.span()),
                    );
                    return self.err_expr(pos);
                }
                _ => {
                    // compiler.md §339 rule 5: tsc rejects a widened string encoding,
                    // so this diagnostic carries no divergence block.
                    let value = self.check_expr(encoding, Some(&Type::Str), fx);
                    let value = self.apparent_expr(value);
                    let site = if value.ty == Type::Str {
                        RejectionSite::FileModuleEncoding
                    } else {
                        RejectionSite::FileModuleArguments
                    };
                    if value.ty != Type::Error {
                        self.file_error(site, FORMS, value.pos.clone());
                    }
                    return self.err_expr(pos);
                }
            }
            Op::ReadText
        };
        let value = hir::Expr {
            pending_work: None,
            kind: hir::ExprKind::Call {
                reference_writes: Vec::new(),
                box_fill: false,
                callee: hir::Callee::Standard(op),
                args,
            },
            ty: Type::async_handle(op.result()),
            pos,
        };
        self.track_async_call_result(value, fx)
    }
}
