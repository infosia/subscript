//! One statement-exit predicate for return checks, scope exits, and site facts (§164 rule 1).

use crate::hir::{AmbientFn, Callee, ExprKind, Stmt, SwitchCase};

#[derive(Clone, Copy)]
struct Exits {
    next: bool,
    breaks: bool,
    continues: bool,
}

impl Exits {
    const NEXT: Self = Self {
        next: true,
        breaks: false,
        continues: false,
    };
    const STOP: Self = Self {
        next: false,
        breaks: false,
        continues: false,
    };

    fn followed_by(self, tail: Self) -> Self {
        Self {
            next: self.next && tail.next,
            breaks: self.breaks || (self.next && tail.breaks),
            continues: self.continues || (self.next && tail.continues),
        }
    }

    fn either(self, other: Self) -> Self {
        Self {
            next: self.next || other.next,
            breaks: self.breaks || other.breaks,
            continues: self.continues || other.continues,
        }
    }
}

/// True when every alias value has a label (§428 rule 7).
/// The checker requires every member label before it constructs this HIR.
pub fn alias_switch_has_all_labels(ty: &crate::types::Type, cases: &[SwitchCase]) -> bool {
    use crate::types::Type;
    match ty {
        Type::StringAlias(_) => true,
        _ if matches!(
            ty.nullable_switch_discriminant(),
            Some(Type::StringAlias(_))
        ) =>
        {
            cases.iter().any(|case| {
                case.test
                    .as_ref()
                    .is_some_and(|test| matches!(test.kind, ExprKind::Null))
            })
        }
        _ => false,
    }
}

/// True when control can leave `statements` at their end: the one
/// predicate of `compiler.md` §101 rule 2. The lowering places the hooks
/// at the end of a `using` scope only when it answers true (§115.5
/// rule 5).
pub fn sequence_can_fall_through(statements: &[Stmt]) -> bool {
    sequence_exits(statements).next
}

fn sequence_exits(statements: &[Stmt]) -> Exits {
    let mut result = Exits::NEXT;
    for statement in statements {
        if !result.next {
            break;
        }
        result = result.followed_by(exits(statement));
    }
    result
}

fn loop_exits(condition: Option<&crate::hir::Expr>, body: &[Stmt]) -> Exits {
    Exits {
        next: condition.is_some_and(|cond| !matches!(cond.kind, ExprKind::Bool(true)))
            || sequence_exits(body).breaks,
        breaks: false,
        continues: false,
    }
}

/// A `do…while` reaches its test from the end of its body and from each
/// `continue` (§203.1 rule 2).
fn do_while_exits(body: &[Stmt], condition: &crate::hir::Expr) -> Exits {
    let body = sequence_exits(body);
    let tested = body.next || body.continues;
    Exits {
        next: body.breaks || (tested && !matches!(condition.kind, ExprKind::Bool(true))),
        breaks: false,
        continues: false,
    }
}

fn exits(statement: &Stmt) -> Exits {
    match statement {
        Stmt::Let { .. }
        | Stmt::ForOf {
            name: _,
            ty: _,
            subject: _,
            kind: _,
            body: _,
            pos: _,
        }
        | Stmt::GeneratorForOf {
            name: _,
            ty: _,
            mutable: _,
            subject: _,
            body: _,
            pos: _,
        } => Exits::NEXT,
        Stmt::Return { .. } | Stmt::Throw { .. } => Exits::STOP,
        Stmt::Continue(_) => Exits {
            next: false,
            breaks: false,
            continues: true,
        },
        Stmt::Break(_) => Exits {
            next: false,
            breaks: true,
            continues: false,
        },
        Stmt::Expr(expr) => match &expr.kind {
            ExprKind::Call {
                callee: Callee::Ambient(AmbientFn::Unreachable),
                ..
            } => Exits::STOP,
            _ => Exits::NEXT,
        },
        Stmt::Block(body) => sequence_exits(body),
        // A hook that raises leaves through the exception edge, so each
        // exit of the scope is an exit of its body.
        Stmt::Using {
            body,
            finalizer,
            bindings: _,
            pos: _,
        } => {
            let body = sequence_exits(body);
            let Some(finalizer) = finalizer else {
                return body;
            };
            let tail = sequence_exits(finalizer);
            Exits {
                next: body.next && tail.next,
                breaks: tail.breaks || (tail.next && body.breaks),
                continues: tail.continues || (tail.next && body.continues),
            }
        }
        // The handler runs after a raise anywhere in the body, so each
        // exit of either block is an exit of the statement.
        Stmt::Try {
            body,
            handler,
            binding: _,
            pos: _,
        } => sequence_exits(body).either(sequence_exits(handler)),
        Stmt::If {
            cond,
            then,
            els,
            pos: _,
        } => {
            let then = sequence_exits(then);
            let els = els.as_deref().map_or(Exits::NEXT, sequence_exits);
            match cond.kind {
                ExprKind::Bool(true) => then,
                ExprKind::Bool(false) => els,
                _ => then.either(els),
            }
        }
        Stmt::While { cond, body, pos: _ } => loop_exits(Some(cond), body),
        Stmt::DoWhile { body, cond, pos: _ } => do_while_exits(body, cond),
        Stmt::For {
            init,
            cond,
            body,
            step: _,
            pos: _,
        } => init
            .as_deref()
            .map_or(Exits::NEXT, exits)
            .followed_by(loop_exits(cond.as_ref(), body)),
        Stmt::Switch {
            disc,
            cases,
            pos: _,
        } => {
            let dispatch = if cases.iter().any(|case| case.test.is_none())
                || alias_switch_has_all_labels(&disc.ty, cases)
            {
                Exits::STOP
            } else {
                Exits::NEXT
            };
            let result = dispatch.either(case_exits(cases));
            Exits {
                next: result.next || result.breaks,
                breaks: false,
                continues: result.continues,
            }
        }
    }
}

/// The exits of the case bodies of a `switch`, with each case entered by
/// dispatch and by fall-through from the case before it.
fn case_exits(cases: &[SwitchCase]) -> Exits {
    let mut result = Exits::STOP;
    let mut suffix = Exits::NEXT;
    for case in cases.iter().rev() {
        suffix = sequence_exits(&case.body).followed_by(suffix);
        result = result.either(suffix);
    }
    result
}

/// True when a case of a `switch` completes it normally: a `break` that
/// leaves the `switch`, or the end of the last case. The dispatch edge
/// that matches no case is not an exit here (§200.1 rule 2).
pub(super) fn switch_cases_complete_normally(cases: &[SwitchCase]) -> bool {
    let result = case_exits(cases);
    result.next || result.breaks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{check_program, hir, SourceFile};

    /// True when a statement has a normal exit, separate from return,
    /// break, or continue.
    fn can_fall_through(statement: &Stmt) -> bool {
        exits(statement).next
    }

    fn body(source: &str) -> Vec<Stmt> {
        let source =
            format!("function probe(flag: boolean, n: i32, values: i32[]): void {{ {source} }}");
        let module = check_program(&[SourceFile::new("fallthrough.ts", source)])
            .expect("accepted statement fixture");
        module.functions[0].body.clone()
    }

    #[test]
    fn every_statement_kind_has_its_admitted_exits() {
        let cases = [
            ("let local: i32 = 1;", true),
            ("print(\"next\");", true),
            ("unreachable();", false),
            ("return;", false),
            ("{}", true),
            ("{ return; }", false),
            ("if (flag) { return; }", true),
            ("if (flag) { return; } else { return; }", false),
            ("if (true) { return; }", false),
            ("if (false) { return; }", true),
            ("if (false) {} else { return; }", false),
            ("while (flag) { return; }", true),
            ("while (false) { return; }", true),
            ("while (true) { return; }", false),
            ("while (true) {}", false),
            ("while (true) { break; }", true),
            ("for (; flag;) { return; }", true),
            ("for (; false;) { return; }", true),
            ("for (;;) { return; }", false),
            ("for (; true;) {}", false),
            ("for (;;) { break; }", true),
            ("for (let i: i32 = 0;; i += 1) { return; }", false),
            ("do { return; } while (flag);", false),
            ("do { return; } while (false);", false),
            ("do {} while (flag);", true),
            ("do {} while (true);", false),
            ("do { break; } while (true);", true),
            ("do { if (flag) { continue; } return; } while (flag);", true),
            (
                "do { if (flag) { continue; } return; } while (true);",
                false,
            ),
            ("switch (n) { case 0: return; }", true),
            ("switch (n) { case 0: return; default: return; }", false),
            ("switch (n) { case 0: default: return; }", false),
            ("switch (n) { default: case 0: return; }", false),
            ("switch (n) { default: return; case 0: break; }", true),
            ("switch (n) { default: if (flag) { break; } return; }", true),
            ("switch (n) { default: {} }", true),
        ];
        for (source, expected) in cases {
            let statements = body(source);
            assert_eq!(statements.len(), 1, "{source}");
            assert_eq!(can_fall_through(&statements[0]), expected, "{source}");
        }
        for source in ["while (true) { break; }", "while (true) { continue; }"] {
            let statements = body(source);
            let Stmt::While {
                body,
                cond: _,
                pos: _,
            } = &statements[0]
            else {
                panic!("while fixture");
            };
            assert!(!can_fall_through(&body[0]), "{source}");
        }
        // A fused traversal admits an empty container, even when its body stops.
        for source in [
            "for (const v of values) {}",
            "for (const v of values) { return; }",
        ] {
            let statements = body(source);
            let Stmt::Block(block) = &statements[0] else {
                panic!("for-of subject scope");
            };
            let statement = block.last().expect("for-of loop");
            assert!(matches!(
                statement,
                Stmt::ForOf {
                    name: _,
                    ty: _,
                    subject: _,
                    kind: _,
                    body: _,
                    pos: _
                } | Stmt::GeneratorForOf {
                    name: _,
                    ty: _,
                    mutable: _,
                    subject: _,
                    body: _,
                    pos: _
                }
            ));
            assert!(can_fall_through(statement));
        }
    }

    #[test]
    fn switch_cases_complete_normally_ignores_the_unmatched_dispatch() {
        let cases = [
            ("switch (n) { case 0: return; case 1: return; }", false),
            ("switch (n) { case 0: case 1: return; }", false),
            (
                "switch (n) { case 0: { return; } case 1: unreachable(); }",
                false,
            ),
            ("switch (n) { case 0: return; case 1: break; }", true),
            ("switch (n) { case 0: if (flag) { break; } return; }", true),
            (
                "switch (n) { case 0: return; case 1: print(\"end\"); }",
                true,
            ),
            (
                "switch (n) { case 0: print(\"next\"); case 1: return; }",
                false,
            ),
            ("switch (n) {}", false),
        ];
        for (source, expected) in cases {
            let statements = body(source);
            let Stmt::Switch {
                cases,
                disc: _,
                pos: _,
            } = &statements[0]
            else {
                panic!("switch fixture: {source}");
            };
            assert_eq!(switch_cases_complete_normally(cases), expected, "{source}");
        }
    }

    #[test]
    fn only_reachable_breaks_leave_their_own_loop() {
        let cases = [
            ("if (flag) { break; }", true),
            ("{ break; }", true),
            ("if (false) { break; }", false),
            ("if (true) { continue; } break;", false),
            ("return; break;", false),
            ("unreachable(); break;", false),
            ("continue; break;", false),
            ("while (true) { break; }", false),
            ("for (;;) { break; }", false),
            ("for (const v of values) { break; }", false),
            ("switch (n) { default: break; }", false),
            ("switch (n) { default: break; } break;", true),
            ("switch (n) { default: continue; } break;", false),
            (
                "switch (n) { default: return; case 1: break; } break;",
                true,
            ),
            ("{ for (;;) {} } break;", false),
            ("if (flag) { continue; } else { break; }", true),
        ];
        for (inner, expected) in cases {
            for source in [
                format!("for (;;) {{ {inner} }}"),
                format!("while (true) {{ {inner} }}"),
                format!("do {{ {inner} }} while (true);"),
            ] {
                let statements = body(&source);
                assert_eq!(can_fall_through(&statements[0]), expected, "{source}");
            }
        }
    }

    #[test]
    fn sequence_stops_before_a_later_leavable_statement() {
        let statements = body("for (;;) {} print(\"later\");");
        assert_eq!(statements.len(), 2);
        assert!(can_fall_through(&statements[1]));
        assert!(!sequence_can_fall_through(&statements));
        assert!(sequence_can_fall_through(&[]));
    }

    #[test]
    fn for_initializer_exits_compose_before_the_loop() {
        let mut statements = body("for (;;) { break; }");
        let Stmt::For {
            init,
            cond: _,
            step: _,
            body: _,
            pos: _,
        } = &mut statements[0]
        else {
            panic!("for fixture");
        };
        *init = Some(Box::new(hir::Stmt::Return {
            value: None,
            pos: crate::Pos::new("fallthrough.ts", 1, 1),
        }));
        assert!(!can_fall_through(&statements[0]));
    }
}
