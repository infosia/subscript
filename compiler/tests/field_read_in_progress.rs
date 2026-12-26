//! §419: field readers name annotations; structural comparison does not decide an active field.
//! Cost: seven checker calls; no native build.
use subscript_compiler::{check_program, divergence::Divergence, RuleCode, SourceFile};
// tsc results measured with the repository tsconfig and prelude/lang.d.ts.
#[test]
fn field_readers_and_structural_comparison() {
    // direct: tsc accepts.
    {
        let result = check_program(&[SourceFile::entry(
            "main.ts",
            r#"class C { v = 3; s = JSON.stringify(new C()); } export function main(): void {}"#,
        )]);
        let errors = result.unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code, RuleCode::S100);
        assert_eq!(
            errors[0].divergence,
            Some(Divergence::FieldTypeReadInProgress)
        );
        assert_eq!(errors[0].message, "the type of field `s` is read before its initializer has a type; add a type annotation to the field");
    }
    // global: tsc accepts.
    {
        let result = check_program(&[SourceFile::entry(
            "main.ts",
            r#"class A { n = 1; s = JSON.stringify(g); } const g = new A(); export function main(): void {}"#,
        )]);
        let errors = result.unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code, RuleCode::S100);
        assert_eq!(
            errors[0].divergence,
            Some(Divergence::FieldTypeReadInProgress)
        );
        assert_eq!(errors[0].message, "the type of field `s` is read before its initializer has a type; add a type annotation to the field");
    }
    // owner: tsc accepts.
    {
        let result = check_program(&[SourceFile::entry(
            "main.ts",
            r#"class Doc { owner: Editor | null = null; } class Editor { doc = new Doc(); snapshot = JSON.stringify(this.doc); } export function main(): void {}"#,
        )]);
        let errors = result.unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code, RuleCode::S100);
        assert_eq!(
            errors[0].divergence,
            Some(Divergence::FieldTypeReadInProgress)
        );
        assert_eq!(errors[0].message, "the type of field `snapshot` is read before its initializer has a type; add a type annotation to the field");
    }
    // annotated: tsc accepts.
    {
        let result = check_program(&[SourceFile::entry(
            "main.ts",
            r#"class C { v = 3; s: string = JSON.stringify(new C()); } export function main(): void {}"#,
        )]);
        assert!(result.is_ok(), "{result:?}");
    }
    // cycle: tsc TS7022,TS2448.
    {
        let result = check_program(&[SourceFile::entry(
            "main.ts",
            r#"const a = b + 1; const b = a + 1; export function main(): void {}"#,
        )]);
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|d| d.message
            == "initializer type depends on its own undecided type"
            && d.divergence.is_none()));
    }
    // structural: tsc TS2345.
    {
        let result = check_program(&[SourceFile::entry(
            "main.ts",
            r#"class Player { hp = 10; threat = weigh(new Enemy()) + 1; name = "p"; } class Enemy { hp = 5; threat = 3; } function weigh(p: Player): i32 { return p.hp; } export function main(): void {}"#,
        )]);
        let errors = result.unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code, RuleCode::S005);
        assert_eq!(
            errors[0].message,
            "nominal types are not interchangeable: the argument expects `Player`, got `Enemy`"
        );
        assert_eq!(
            errors[0].note,
            Some("Classes are nominal. Make an object of the declared class.")
        );
        assert_eq!(errors[0].divergence, None);
    }
    // control: tsc accepts.
    {
        let result = check_program(&[SourceFile::entry(
            "main.ts",
            r#"class Player { hp = 10; threat = 1; } class Enemy { hp = 5; threat = 3; } function weigh(p: Player): i32 { return p.hp; } const q = weigh(new Enemy()); export function main(): void {}"#,
        )]);
        let errors = result.unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code, RuleCode::S005);
        assert_eq!(
            errors[0].message,
            "nominal types are not interchangeable: the argument expects `Player`, got `Enemy`"
        );
        assert_eq!(errors[0].divergence, Some(Divergence::NominalClassIdentity));
    }
}

/// §420 rule 5: field diagnostics suppress JSON reader diagnostics.
/// Cost: four checker calls; no subprocess.
#[test]
fn json_field_errors_suppress_reader_findings() {
    for (call, fields) in [
        ("JSON.parse<C>(\"{}\")", "a = missing; #p = 1;"),
        (
            "JSON.parse<C>(\"{}\")",
            "a = missing; d: Date = new Date(0);",
        ),
        (
            "JSON.stringify(new C())",
            "a = missing; e: Error = new Error(\"x\");",
        ),
        (
            "JSON.stringify(new C())",
            "e: Error = new Error(\"x\"); a = missing;",
        ),
    ] {
        let source = format!(
            "class H {{ c = {call}; }} class C {{ {fields} }} export function main(): void {{}}"
        );
        let column = source.find("missing").unwrap() as u32 + 1;
        let errors = check_program(&[SourceFile::entry("main.ts", source)]).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code, RuleCode::S016);
        assert_eq!(errors[0].pos.line, 1);
        assert_eq!(errors[0].pos.col, column);
        assert_eq!(errors[0].message, "unknown name `missing`");
    }
}
