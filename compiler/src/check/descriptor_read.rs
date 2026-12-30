//! Operand permits for defaulted descriptor reads (§441.1a).
use super::{rejection::RejectionSite, Checker};
use crate::{
    hir::{self, ExprKind},
    types::Type,
};
use oxc_ast::ast;
use oxc_span::{GetSpan, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Permit {
    Value,
    Fallback,
    Test,
}

impl Checker<'_> {
    pub(super) fn permit_descriptor(&mut self, operand: &ast::Expression<'_>, kind: Permit) {
        if kind == Permit::Test {
            self.mark_truth_operand(operand);
        }
        self.staying
            .descriptor_permits
            .insert(self.pos(Self::descriptor_operand_span(operand)), kind);
    }

    // §447 rule 7: truth context is independent of a descriptor read permit.
    pub(super) fn mark_truth_operand(&mut self, operand: &ast::Expression<'_>) {
        let operand = super::expr::unparen_expr(operand);
        self.staying.truth_operands.insert(self.pos(operand.span()));
        if let ast::Expression::Identifier(id) = operand {
            self.staying.truth_identifiers.insert(self.pos(id.span));
        }
    }

    pub(super) fn descriptor_operand_span(operand: &ast::Expression<'_>) -> Span {
        let operand = super::expr::unparen_expr(operand);
        let member = match operand {
            ast::Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
            _ => operand.as_member_expression(),
        };
        if let Some(ast::MemberExpression::StaticMemberExpression(member)) = member {
            member.property.span
        } else {
            operand.span()
        }
    }

    pub(super) fn defaulted_descriptor_read(&self, value: &hir::Expr) -> bool {
        self.staying.descriptor_reads.contains(&value.pos)
    }

    // §441 rules 1 and 4: every read requires its own operand permit.
    pub(super) fn decide_descriptor_read(&mut self, value: &hir::Expr) {
        let ExprKind::Field { obj, name } = &value.kind else {
            return;
        };
        let Type::Class(id) = self.apparent_type(&obj.ty) else {
            return;
        };
        if !self.classes[id.0].is_descriptor
            || !self.classes[id.0]
                .fields
                .iter()
                .any(|field| field.name == *name && field.is_defaulted)
        {
            return;
        }
        self.staying.descriptor_reads.insert(value.pos.clone());
        let permitted = match self.staying.descriptor_permits.get(&value.pos) {
            Some(Permit::Value | Permit::Fallback) => true,
            Some(Permit::Test) => {
                self.apparent_type(&value.ty) == Type::Bool
                    || self.nullable_has_no_false_value(&value.ty)
            }
            None => false,
        };
        if !permitted {
            let class = &self.classes[id.0].name;
            let ty = self.type_name(&value.ty);
            let ty = if matches!(self.apparent_type(&value.ty), Type::Func(..)) {
                format!("({ty})")
            } else {
                ty
            };
            self.reject_subset(
                RejectionSite::DescriptorDefaultedMemberRead,
                format!("member `{name}` of `{class}`: tsc reads `{ty} | undefined` here; read the member with `??` into a local; for a value member, store the local back; for a binding pattern, name the member in an expression"),
                value.pos.clone(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{check_program, SourceFile};
    fn checks(field: &str, body: &str) -> bool {
        let literal = if field.contains("?:") {
            "{}"
        } else {
            "{ x: 1 }"
        };
        let source = format!("type A = \"x\" | \"y\"; @Descriptor class D {{ {field} }} export function main(): void {{ const d: D = {literal}; {body} }}");
        check_program(&[SourceFile::new("test.ts", &source)]).is_ok()
    }
    fn rejects_read(field: &str, body: &str) -> bool {
        let source = format!("@Descriptor class D {{ {field} }} export function main(): void {{ const d: D = {{}}; {body} }}");
        check_program(&[SourceFile::new("test.ts", &source)])
            .err()
            .is_some_and(|errors| {
                errors
                    .iter()
                    .any(|error| error.message.contains("tsc reads"))
            })
    }
    /// §441 rules 3a and 3b: conversions keep read facts; values have no storage.
    #[test]
    fn converted_reads_and_value_stores() {
        for comparison in ["got !== d.x", "d.x !== got"] {
            for body in [
                format!("if ({comparison}) {{}} else {{ got.toUpperCase(); }}"),
                format!("if ({comparison}) {{ return; }} got.toUpperCase();"),
                format!("!({comparison}) && got.toUpperCase() === \"X\";"),
            ] {
                let source = format!("type A = \"x\" | \"y\"; @Descriptor class D {{ x?: A = \"x\"; }} function f(): void {{ const m: Map<string, string> = new Map<string, string>(); const got = m.get(\"x\"); const d: D = {{}}; {body} }} export function main(): void {{}}");
                assert!(
                    check_program(&[SourceFile::new("test.ts", &source)]).is_err(),
                    "{body}"
                );
                let control = source
                    .replace("x?: A = \"x\"", "x!: A")
                    .replace("const d: D = {}", "const d: D = { x: \"x\" }");
                assert!(
                    check_program(&[SourceFile::new("test.ts", &control)]).is_ok(),
                    "{body}"
                );
            }
        }
        let prefix = "@ValueType class V { x: i32 = 0; } @Descriptor class D { v?: V = new V(); a?: FixedArray<i32, 1> = [0]; } export function main(): void { const d: D = {};";
        for store in [
            "(d.v ?? new V()).x = 9;",
            "(d.v ?? new V()).x++;",
            "(d.v ?? new V()).x += 9;",
            "(d.a ?? [0])[0] = 9;",
            "(d.a ?? [0])[0]++;",
            "(d.a ?? [0])[0] += 9;",
        ] {
            let source = format!("{prefix} {store} }}");
            let errors = check_program(&[SourceFile::new("test.ts", &source)]).unwrap_err();
            assert!(
                errors
                    .iter()
                    .any(|e| e.message.contains("this write changes a copy")),
                "{errors:?}"
            );
        }
        let source = "@Descriptor class D { x?: string = \"x\"; } function f(got: string | null): void { const d: D = {}; if (got === d.x) { got.toUpperCase(); } } export function main(): void {}";
        assert!(check_program(&[SourceFile::new("test.ts", source)]).is_ok());
    }
    /// §441 rule 3b: reference results retain shared storage.
    #[test]
    fn nested_value_store_and_reference_controls() {
        let source = "@ValueType class V { x: i32 = 0; } @Descriptor class Q { p?: V = new V(); } @Descriptor class Z { q?: Q = {}; } export function main(): void { const z: Z = {}; const d = new V(); ((z.q ?? {}).p ?? d).x = 9; }";
        let errors = check_program(&[SourceFile::new("test.ts", source)]).unwrap_err();
        assert!(errors
            .iter()
            .any(|e| e.message.contains("this write changes a copy")));
        for class in [
            "class V { x: i32 = 0; }",
            "@Descriptor class V { x!: i32; }",
        ] {
            let init = if class.starts_with('@') {
                "{ x: 0 }"
            } else {
                "new V()"
            };
            let source = format!("{class} @Descriptor class D {{ v?: V = {init}; }} export function main(): void {{ const d: D = {{}}; (d.v ?? {init}).x = 9; }}");
            assert!(check_program(&[SourceFile::new("test.ts", &source)]).is_ok());
        }
    }
    /// §441 rule 3. Cost: three small checker calls; no backend or tsc process.
    #[test]
    fn fallback_has_the_member_type() {
        assert!(checks("x?: i32 = 1;", "const x: i32 = d.x ?? 0;"));
        assert!(!checks("x?: i32 = 1;", "const x: i32 = d.x ?? false;"));
        assert!(!checks("x!: i32;", "const x: i32 = d.x ?? 0;"));
    }
    /// §441 rule 4. Cost: two small checker calls; no backend or tsc process.
    #[test]
    fn member_read_callers_require_permits() {
        for body in [
            "d.x;",
            "const { x } = d;",
            "const { x: y } = d;",
            "function f({ x }: D): void {} f(d);",
            "for (const { x } of [d]) {}",
            "d.x += 1;",
            "d.x ??= 1;",
        ] {
            assert!(rejects_read("x?: i32 = 1;", body), "{body}");
            assert!(checks("x!: i32;", body) || body.contains("??="), "{body}");
        }
        for body in [
            "const q: D | null = d; q?.x.toString();",
            "const q: D | null = d; const n: i32 = q?.x ?? 0;",
        ] {
            let result = checks("x?: i32 = 1;", body);
            assert_eq!(result, body.contains("??"), "{body}");
        }
    }
    /// §441.1a: callable fields and constrained receivers use the common decision.
    #[test]
    fn callable_and_constrained_reads_require_permits() {
        for body in ["d.x();", "const n: i32 = d.x();"] {
            assert!(rejects_read("x?: () => i32 = (): i32 => 1;", body));
            let source = format!("@Descriptor class D {{ x!: () => i32; }} export function main(): void {{ const d: D = {{ x: (): i32 => 1 }}; {body} }}");
            assert!(check_program(&[SourceFile::new("test.ts", &source)]).is_ok());
        }
        let body = "function f<T extends D>(o: T): void { o.x; } f(d);";
        assert!(rejects_read("x?: i32 = 1;", body));
        assert!(checks("x!: i32;", body));
    }
    /// §441 rule 1: a logical assignment reads the member storage.
    #[test]
    fn logical_assignment_requires_a_read_permit() {
        for body in ["d.x &&= false;", "d.x ||= true;"] {
            assert!(rejects_read("x?: boolean = true;", body));
            let source = format!("@Descriptor class D {{ x!: boolean; }} export function main(): void {{ const d: D = {{ x: true }}; {body} }}");
            assert!(check_program(&[SourceFile::new("test.ts", &source)]).is_ok());
        }
    }
    /// §441 rules 3 and 3a: values carry no place or presence proof.
    #[test]
    fn permitted_reads_do_not_prove_presence() {
        let equality = include_str!("../../../corpus/reject/r730-descriptor-read-equality.ts");
        assert!(check_program(&[SourceFile::new("test.ts", equality)]).is_err());
        let source = r#"@Descriptor class J { p!: string | null; }
        @Descriptor class H { j?: J = { p: null }; }
        function useValue(s: string): void {}
        export function main(): void {
            const h: H = { j: { p: "q" } }; const d: J = { p: null };
            if ((h.j ?? d).p !== null) { useValue((h.j ?? d).p); }
        }"#;
        assert!(check_program(&[SourceFile::new("test.ts", source)]).is_err());
    }
    /// §441 rule 5. Cost: three small checker calls; no backend or tsc process.
    #[test]
    fn store_and_read_differ() {
        assert!(checks("x?: i32 = 1;", "d.x = 2;"));
        assert!(!checks("x?: i32 = 1;", "d.x += 2;"));
        assert!(checks("x!: i32;", "d.x += 2;"));
    }
    /// §441 rule 6. Cost: six small checker calls; no backend or tsc process.
    #[test]
    fn other_members_keep_their_rules() {
        assert!(checks("x!: i32;", "const x: i32 = d.x;"));
        assert!(!checks("x?: i32 = 1;", "const x: i32 = d.x;"));
        assert!(!checks("x?: A;", "const x: A = d.x;"));
        assert!(!checks("x?: A;", "const { x } = d;"));
        assert!(checks(
            "x?: A;",
            "if (d.x !== undefined) { const x: A = d.x; }"
        ));
        assert!(check_program(&[SourceFile::new("test.ts", "class D { x: i32 = 1; } export function main(): void { const d: D = new D(); const x: i32 = d.x; }")]).is_ok());
    }
    /// §441 rule 2. Cost: three small checker calls; no backend or tsc process.
    #[test]
    fn named_lambda_defaults_permit_explicit_arguments() {
        let with_default = "const f = (x: i32 = 0): void => {}; f(d.x);";
        let without_default = "const f = (x: i32): void => {}; f(d.x);";
        assert!(checks("x?: i32 = 1;", with_default));
        assert!(!checks("x?: i32 = 1;", without_default));
        assert!(checks("x!: i32;", without_default));
    }
    /// §441 rule 2: only a switch with a default permits the discriminant read.
    #[test]
    fn switch_requires_default() {
        for field in [r#"x?: string = "x";"#, "x?: i32 = 1;", r#"x?: A = "x";"#] {
            assert!(checks(field, "switch (d.x) { default: break; }"));
            assert!(!checks(field, "switch (d.x) {}"));
        }
        assert!(checks(
            r#"x?: A = "x";"#,
            r#"switch (d.x) { case "x": break; default: break; }"#
        ));
        assert!(!checks(
            r#"x?: A = "x";"#,
            r#"switch (d.x) { case "x": break; case "y": break; }"#
        ));
    }
}

#[cfg(test)]
mod absent_tests {
    use crate::{check_program, SourceFile};

    /// §442 rule 5. Cost: twenty small checker invocations, with no code generation.
    #[test]
    fn unguarded_consumers_require_presence() {
        for body in [
            "print(d.x);",
            "const s = `${d.x}`;",
            "const s = \"\" + d.x;",
            "const same = d.x === \"x\";",
            "switch (d.x) { case \"x\": break; case \"y\": break; }",
            "const other: D = { x: d.x };",
            "take(d.x);",
            "text(d.x);",
            "const other: S = { s: d.x };",
            "const x = q?.x;",
        ] {
            let prefix = "type A = \"x\" | \"y\"; @Descriptor class D { x?: A; } function take(x: A): void {} function text(x: string): void {} @Descriptor class S { s!: string; } function f(q: D | null): void { const d: D = {};";
            let source = format!("{prefix} {body} }} export function main(): void {{}}");
            let errors = check_program(&[SourceFile::new("absent.ts", &source)]).unwrap_err();
            let code = if body.contains("q?.") {
                crate::diag::RuleCode::S012
            } else {
                crate::diag::RuleCode::S100
            };
            assert!(
                errors.iter().any(|error| error.code == code),
                "{body}: {errors:?}"
            );
            let control = if body.contains("q?.") {
                source.replace("const x = q?.x;", "const x = q?.x ?? \"y\";")
            } else {
                source.replace(body, &format!("if (d.x !== undefined) {{ {body} }}"))
            };
            assert!(
                check_program(&[SourceFile::new("present.ts", &control)]).is_ok(),
                "{control}"
            );
        }
    }
}

#[cfg(test)]
mod fallback_tests {
    use crate::{check_program, SourceFile};

    /// §442 rule 3. Cost: ten checker invocations, with no code generation.
    #[test]
    fn fallback_uses_the_nullish_join() {
        for operand in ["d.x", "q?.x"] {
            for fallback in ["null", "\"z\"", "a", "s"] {
                let source = format!("type A = \"x\" | \"y\"; @Descriptor class D {{ x?: A; }} function f(q: D | null, a: A | null, s: string): void {{ const d: D = {{}}; const x = {operand} ?? {fallback}; }} export function main(): void {{}}");
                assert!(
                    check_program(&[SourceFile::new("fallback.ts", &source)]).is_ok(),
                    "{source}"
                );
            }
            let source = format!("type A = \"x\" | \"y\"; @Descriptor class D {{ x?: A; }} function f(q: D | null): void {{ const d: D = {{}}; const x: A = {operand} ?? \"z\"; }} export function main(): void {{}}");
            let errors = check_program(&[SourceFile::new("fallback.ts", &source)]).unwrap_err();
            assert!(
                errors.iter().any(|e| e.code == crate::diag::RuleCode::S100
                    && e.message == "type mismatch: the initializer expects `A`, got `string`"),
                "{errors:?}"
            );
        }
    }
    /// §442 rule 5. Cost: three checker invocations, with no code generation.
    #[test]
    fn chain_reads_the_presence_fact() {
        let source = "type A = \"x\" | \"y\"; @Descriptor class D { x?: A; } function f(q: D | null): void { if (q !== null && q.x !== undefined) { print(q?.x.toUpperCase() ?? \"none\"); } } export function main(): void {}";
        assert!(check_program(&[SourceFile::new("chain.ts", source)]).is_ok());
        let errors = check_program(&[SourceFile::new(
            "chain.ts",
            &source.replace(" && q.x !== undefined", ""),
        )])
        .unwrap_err();
        assert!(errors.iter().any(|e| e.code == crate::diag::RuleCode::S100
            && e.message.contains("fallback before the next link")));
        let corrected = source
            .replace(
                "q?.x.toUpperCase() ?? \"none\"",
                "(q?.x ?? \"none\").toUpperCase()",
            )
            .replace(" && q.x !== undefined", "");
        assert!(check_program(&[SourceFile::new("chain.ts", &corrected)]).is_ok());
    }
}
