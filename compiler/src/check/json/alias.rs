//! String-literal alias JSON helpers (§432).
use super::*;

impl Checker<'_> {
    /// Builds the alias validator or constructor with a token discriminant (§432).
    pub(super) fn json_alias_body(
        &self,
        id: crate::types::StringAliasId,
        validate: bool,
        pos: &Pos,
    ) -> Vec<hir::Stmt> {
        let locals = JsonLocals::new(pos);
        let alias = &self.string_aliases[id.0];
        let ret = |value| hir::Stmt::Return {
            value: Some(value),
            pos: pos.clone(),
        };
        let cached = |value: i64, write: bool| {
            self.json_call(
                JsonFn::ParseAliasValue,
                vec![
                    locals.parser(),
                    locals.node(),
                    hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Int(value),
                        ty: Type::I32,
                        pos: pos.clone(),
                    },
                    json_int(i64::from(write), pos),
                ],
                Type::I32,
                pos,
            )
        };
        if !validate {
            return vec![ret(json_cast(cached(0, false), Type::StringAlias(id), pos))];
        }
        let mut body = Vec::new();
        body.push(json_record_false_unless(
            self.json_call(
                JsonFn::ParseIsKind,
                vec![
                    locals.parser(),
                    locals.node(),
                    json_int(JsonKind::STRING, pos),
                ],
                Type::Bool,
                pos,
            ),
            vec![self.json_leaf_record(locals.node(), &alias.name, -1, pos)],
            pos,
        ));
        for (index, member) in alias.members.iter().enumerate() {
            let Some(discriminant) = alias.member_discriminant(index) else {
                self.diags.push(super::super::rejection::diagnostic(
                    super::super::rejection::RejectionSite::NullableAliasNullFlow,
                    "internal error: a JSON alias member has no discriminant (§432)".to_owned(),
                    pos.clone(),
                ));
                return Vec::new();
            };
            body.push(hir::Stmt::If {
                cond: self.json_call(
                    JsonFn::ParseStringEquals,
                    vec![locals.parser(), locals.node(), json_string(member, pos)],
                    Type::Bool,
                    pos,
                ),
                then: vec![
                    hir::Stmt::Expr(cached(discriminant, true)),
                    ret(json_bool(true, pos)),
                ],
                els: None,
                pos: pos.clone(),
            });
        }
        body.push(self.json_leaf_record(locals.node(), &alias.name, -1, pos));
        body.push(ret(json_bool(false, pos)));
        body
    }
}
