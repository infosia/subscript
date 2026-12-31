//! §453 rules 1 to 5: inferred copies retain the facts of their initializer.
use crate::{check_program, SourceFile};

#[test]
fn copies_and_subjects_with_controls() {
    let rows = [
        ("const s = a; print(s);", true),
        ("const s = (a); const t = s; print(t);", true),
        ("const s = a ?? \"d\"; print(s);", true),
        ("const s = id(a); print(s);", true),
        ("const s = flag() ? a : a; print(s);", true),
        ("const s = a; print(`${s}`);", true),
        ("const s = a; print(s + \"x\");", true),
        (
            "const s = a; const f = (): string => { return s; }; print(f());",
            true,
        ),
        ("{ const s = a; print(s); }", true),
        (
            "for (let i = 0; i < 1; i++) { const s = a; print(s); }",
            true,
        ),
        (
            "switch (a) { case \"f\": print(a); break; default: break; }",
            true,
        ),
        ("const s: string = a; print(`${s.length}`);", true),
        ("const s = a; print(`${s.length}`);", false),
        ("const s = a; print(s.toUpperCase());", false),
        ("const s = a; const t = s; print(`${t.length}`);", false),
        (
            "const s = a; const f = (): i32 => { return s.length; };",
            false,
        ),
        (
            "switch (a) { case \"f\": print(`${a.length}`); break; default: break; }",
            false,
        ),
        ("let s = a; print(s);", false),
        ("let s = a; s = \"z\"; print(s);", false),
    ];
    for absence in ["null", "undefined"] {
        for (body, accepted) in rows {
            for control in [false, true] {
                let init: String = if control {
                    "\"f\"".into()
                } else {
                    absence.into()
                };
                let body = body.replace("; print", ";\nprint");
                let source = format!("function flag(): boolean {{ return true; }} function id<T>(v: T): T {{ return v; }} export function main(): void {{ let a: string | {absence} = {init}; [\"f\"].forEach((v: string): void => {{ a = v; }}); if (a !== {absence}) {{\n{body}\n}} }}");
                let result = check_program(&[SourceFile::new("main.ts", source)]);
                assert_eq!(
                    result.is_ok(),
                    control || accepted,
                    "{absence} {body} control={control}: {result:?}"
                );
                if !control && accepted {
                    let rejected = if body.contains("const s") {
                        body.replace("const s: string", "const s")
                            .replace("const s =", "let s =")
                    } else {
                        body.replace("print(a)", "print(`${a.length}`)")
                    };
                    let rejected_source = format!("function flag(): boolean {{ return true; }} function id<T>(v: T): T {{ return v; }} export function main(): void {{ let a: string | {absence} = {absence}; [\"f\"].forEach((v: string): void => {{ a = v; }}); if (a !== {absence}) {{ {rejected} }} }}");
                    let diagnostics = check_program(&[SourceFile::new("main.ts", rejected_source)])
                        .expect_err("rejected control of accepted copy shape");
                    assert!(diagnostics.iter().any(|d| d.code.as_str() == "S011"));
                }
                if !control && !accepted {
                    assert!(result
                        .err()
                        .unwrap_or_default()
                        .iter()
                        .any(|d| d.code.as_str() == "S011"
                            && (d.message.contains("`s`")
                                || d.message.contains("`t`")
                                || d.message.contains("`a`"))));
                }
            }
        }
    }
}

#[test]
fn class_and_array_copies() {
    for (ty, value, member) in [("A", "new A()", "s.x"), ("i32[]", "[1]", "s[0]")] {
        for control in [false, true] {
            for read in [false, true] {
                let init: String = if control {
                    format!("null as {ty} | null")
                } else {
                    "null".into()
                };
                let body = if read {
                    format!("print(`${{{member}}}`);")
                } else {
                    "take(s);".into()
                };
                let source = format!("class A {{ x: i32 = 1; }} function take(v: {ty}): void {{}} export function main(): void {{ let a: {ty} | null = {init}; const xs: {ty}[] = [{value}]; xs.forEach((v: {ty}): void => {{ a = v; }}); if (a !== null) {{ const s = a; {body} }} }}");
                let result = check_program(&[SourceFile::new("main.ts", source)]);
                assert_eq!(
                    result.is_ok(),
                    control || !read,
                    "{ty} {control} {read}: {result:?}"
                );
            }
        }
    }
}

#[test]
fn declaration_contexts_and_scope_controls() {
    let rows = [
        ("{ let a: string | null = null; [\"f\"].forEach((v:string):void=>{ a = v; }); if (a !== null) { const s = a; print(s); } } export function main():void {}", ""),
        ("{ let a: string | null = null as string | null; [\"f\"].forEach((v:string):void=>{ a = v; }); if (a !== null) { const s = a; print(s); } } export function main():void {}", ""),
        ("export function main():void { let a: string | null = null; [\"f\"].forEach((v:string):void=>{ a = v; }); if (a !== null) { const s = a; print(s); } print(s); }", "S016"),
        ("export function main():void { let a: string | null = null as string | null; [\"f\"].forEach((v:string):void=>{ a = v; }); if (a !== null) { const s = a; print(s); } print(s); }", "S016"),
        ("export function main():void { let a: string | null = null; [\"f\"].forEach((v:string):void=>{ a = v; }); if (a !== null) { using s = a; print(s); } }", "S011"),
        ("export function main():void { let a: string | null = null as string | null; [\"f\"].forEach((v:string):void=>{ a = v; }); if (a !== null) { using s = a; print(s); } }", "S100"),
        ("export function main():void { let a: string | null = null; [\"f\"].forEach((v:string):void=>{ a = v; }); if (a !== null) { for (const s = a; false;) { print(s); } } }", ""),
        ("export function main():void { let a: string | null = null as string | null; [\"f\"].forEach((v:string):void=>{ a = v; }); if (a !== null) { for (const s = a; false;) { print(s); } } }", ""),
    ];
    for (source, code) in rows {
        let result = check_program(&[SourceFile::new("main.ts", source)]);
        if code.is_empty() {
            assert!(result.is_ok(), "{source}: {result:?}");
        } else {
            let diagnostics = result.expect_err(source);
            assert_eq!(diagnostics[0].code.as_str(), code, "{source}");
            assert_eq!(diagnostics[0].pos.line, 1);
        }
    }
}

#[test]
fn never_alias_switch_requires_default() {
    for assigned in [false, true] {
        for default in [false, true] {
            for copy in [false, true] {
                let setup = if assigned { "let r: string;" } else { "" };
                let on = if assigned {
                    "r = \"ON\"; break;"
                } else {
                    "return \"ON\";"
                };
                let off = if assigned {
                    "r = \"OFF\"; break;"
                } else {
                    "return \"OFF\";"
                };
                let arm = if default {
                    format!("default: {off}")
                } else {
                    String::new()
                };
                let end = if assigned { "return r;" } else { "" };
                let subject = if copy { "s" } else { "g" };
                let source = format!("type L = \"on\" | \"off\"; let g: L | null = null; function fill(): void {{ g = \"off\"; }} function read(): string {{ g = null; fill(); if (g === null) {{ return \"none\"; }} const s = g; {setup} switch ({subject}) {{ case \"on\": {on} case \"off\": {off} {arm} }} {end} }} export function main(): void {{ print(read()); }}");
                let result = check_program(&[SourceFile::new("main.ts", source)]);
                assert_eq!(
                    result.is_ok(),
                    default,
                    "{assigned} {copy} {default}: {result:?}"
                );
                if !default {
                    assert_eq!(result.expect_err("missing default").len(), 1);
                }
            }
        }
    }
}

#[test]
fn undefined_copy_text_and_corrections() {
    for (absence, optional) in [("undefined", false), ("undefined", true), ("null", false)] {
        let declaration = if optional {
            "p?: string".to_string()
        } else {
            String::new()
        };
        let setup = if optional {
            String::new()
        } else {
            format!("let p: string | {absence} = \"f\";")
        };
        let rejected = format!(
            "function f({declaration}): void {{ {setup}
if (p === {absence}) {{
[\"f\"].forEach((v: string): void => {{ p = v; }});
if (p !== {absence}) {{ const s = p; print(`${{s.length}}`); }}
}}
}} export function main(): void {{}}"
        );
        let ds = check_program(&[SourceFile::new("main.ts", rejected.clone())])
            .expect_err("never member");
        assert_eq!(ds.len(), 1, "{ds:?}");
        assert!(
            ds[0]
                .message
                .contains(&format!("{absence} fact for `s` from the test at line 2")),
            "{ds:?}"
        );
        // §453 rule 2a: apply the diagnostic's correction at the source test.
        let read = format!("if (p !== {absence}) {{ const s = p; print(`${{s.length}}`); }}");
        let test = format!("if (p === {absence}) {{");
        let corrected = rejected
            .replace(&read, "")
            .replace(&test, &format!("{read}\n{test}"));
        assert!(check_program(&[SourceFile::new("main.ts", corrected)]).is_ok());
    }
}

#[test]
fn never_alias_void_switch() {
    for copy in [false, true] {
        let subject = if copy { "s" } else { "g" };
        let source = format!("type L = \"on\" | \"off\"; let g: L | null = null; function fill(): void {{ g = \"off\"; }} export function main(): void {{ g = null; fill(); if (g !== null) {{ const s = g; switch ({subject}) {{ case \"on\": print(\"1\"); break; case \"off\": print(\"2\"); break; }} }} }}");
        assert!(check_program(&[SourceFile::new("main.ts", source)]).is_ok());
    }
}
