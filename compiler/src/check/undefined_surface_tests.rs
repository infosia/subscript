//! §460 checker tests. Cost: in-process checker calls only.
use crate::{check_program, SourceFile};
fn checks(source: &str) -> bool {
    check_program(&[SourceFile::entry("surface.ts", source)]).is_ok()
}
#[test]
fn logical_places_have_absence_twins() {
    for absence in ["undefined", "null"] {
        for operator in ["??=", "||=", "&&="] {
            for (declaration, setup, place) in [
                ("", "let x:A|ABS=ABS;", "x"),
                ("", "", "parameter"),
                ("class H { x:A|ABS=ABS; }", "const h=new H();", "h.x"),
                ("class H { static x:A|ABS=ABS; }", "", "H.x"),
                ("", "const xs:(A|ABS)[]=[ABS];", "xs[0]"),
                ("let m:A|ABS=ABS;", "", "m"),
                ("class H { [i:i32]:A|ABS; v:A|ABS=ABS; get(i:i32):A|ABS{return this.v;} set(i:i32,v:A|ABS):void{this.v=v;} }", "const h=new H();", "h[0]"),
                ("class H { v:A|ABS=ABS; get x():A|ABS{return this.v;} set x(v:A|ABS){this.v=v;} }", "const h=new H();", "h.x"),
            ] {
                let source=format!("class A {{}} {declaration} function f(parameter:A|ABS):void{{{setup} {place} {operator} ABS;}} export function main():void{{f(ABS);}}").replace("ABS",absence);
                assert!(checks(&source), "{source}");
                let wrong = if absence == "undefined" { "null" } else { "undefined" };
                let control = source.replace(
                    &format!("{place} {operator} {absence};"),
                    &format!("{place} {operator} {wrong};"),
                );
                let errors = check_program(&[SourceFile::entry("surface.ts", &control)])
                    .expect_err("the absence spelling must match");
                assert!(errors.iter().any(|d| d.code.as_str() == "S100"), "{control}: {errors:?}");
            }
        }
    }
}
#[test]
fn switch_labels_match_the_subject() {
    for (absence, wrong) in [("undefined", "null"), ("null", "undefined")] {
        for (label, accepted) in [(absence, true), (wrong, false)] {
            let source=format!("function f(s:string|{absence}):void{{switch(s){{case {label}:break;}}}} export function main():void{{}}");
            assert_eq!(checks(&source), accepted, "{source}");
        }
    }
}
#[test]
fn other_switch_subjects_keep_the_null_verdict() {
    for ty in ["A", "A[]"] {
        let source=format!("class A {{}} function f(s:{ty}|undefined):void{{switch(s){{case undefined:break;}}}} export function main():void{{}}");
        assert_eq!(
            checks(&source),
            checks(&source.replace("undefined", "null"))
        );
    }
}
#[test]
fn index_signature_requires_matching_get_spelling() {
    for result in ["undefined", "null"] {
        let source=format!("class A {{}} class H {{ [i:i32]:A|undefined; get(i:i32):A|{result}{{return {result};}} set(i:i32,v:A|undefined):void{{}} }} export function main():void{{const h=new H();h[0]=undefined;}}");
        assert_eq!(checks(&source), result == "undefined", "{source}");
    }
}
#[test]
fn wrong_label_explanations_check() {
    for example in [
        &super::rejection::emission::SWITCH_UNDEFINED_LABEL,
        &super::rejection::emission::SWITCH_NULL_LABEL,
        &super::rejection::emission::SWITCH_NONNULL_UNDEFINED,
    ] {
        assert!(!checks(&format!(
            "{} export function main():void{{}}",
            example.ts
        )));
        assert!(checks(&format!(
            "{} export function main():void{{}}",
            example.subscript
        )));
    }
}
#[test]
fn switch_absence_diagnostic_texts() {
    let rows = [
        ("function f(s:string|undefined):void{switch(s){case null:break;}}", "the label `null` never equals a `string | undefined` value; write `case undefined`"),
        ("function f(s:string|null):void{switch(s){case undefined:break;}}", "the label `undefined` never equals a `string | null` value; write `case null`"),
        ("function f(s:string):void{switch(s){case undefined:break;}}", "case undefined is not defined for `string`; only a nullable type has an undefined value"),
        ("function f(s:i32):void{switch(s){case undefined:break;}}", "case undefined is not defined for `i32`; only a nullable type has an undefined value"),
        ("enum E{A,B} function f(s:E):void{switch(s){case undefined:break;}}", "case undefined is not defined for `E`; only a nullable type has an undefined value"),
        ("function f<T>(s:T|undefined):void{switch(s){case undefined:break;}}", "case undefined needs a concrete nullable string or alias discriminant; type parameter in `T | undefined` has no instance label representation"),
        ("function su(n:i32):string|undefined{return undefined;} function f(s:string|undefined):void{switch(s){case su(0):break;}}", "case label has nullable type `string | undefined`; test the label value with `!== undefined` first, or use `case undefined`"),
    ];
    for (source, expected) in rows {
        let source = format!("{source} export function main():void{{}}");
        let diagnostics = check_program(&[SourceFile::entry("surface.ts", &source)])
            .expect_err("the case label must fail");
        assert!(
            diagnostics.iter().any(|d| d.message == expected),
            "{expected}: {diagnostics:?}"
        );
    }
}

#[test]
fn rejected_switch_subject_has_one_diagnostic() {
    for (parameter, subject) in [
        ("s:A|undefined", "s"),
        ("s:A|null", "s"),
        ("s:A", "s"),
        ("s:f64", "s"),
        ("s:boolean", "s"),
        ("", "unknown"),
    ] {
        for label in ["undefined", "null"] {
            let source = format!("class A {{}} function f({parameter}):void{{switch({subject}){{case {label}:break;}}}} export function main():void{{}}");
            let errors = check_program(&[SourceFile::entry("surface.ts", &source)])
                .expect_err("the subject must fail");
            assert_eq!(errors.len(), 1, "{source}: {errors:?}");
        }
    }
}
#[test]
fn logical_assignment_value_has_the_place_type() {
    for absence in ["undefined", "null"] {
        let source = format!("class A {{}} function f(x:A|{absence}):A|{absence}{{return (x ??= {absence});}} export function main():void{{}}");
        assert!(checks(&source), "{source}");
        let control = source.replace(&format!("):A|{absence}{{return"), "):A{return");
        assert!(!checks(&control), "{control}");
    }
}
