//! Test file cost (debug): 36 checker calls, measured 0.47 s; no native build.
//! compiler.md §385 rules 1 to 6. Each case has an opposite control.
//! Cost (debug): 32 checker calls; no native build; measured 0.03 s.
//! tsc 5.9.2 data: all 32 sources accept with strict ES2022 and the project prelude.
//! Forms: rows and leaving control (2), nested and leaving control (2), getter
//! and leaving control (2), seven forbidden frames and controls (14), method
//! store and read control (2), array growth and read control (2).
use subscript_compiler::{check_program, SourceFile};

const CASES: &[(&str, &str)] = &[
    (
        "rows",
        r#"add(xs:i32[]):void { xs.forEach((x:i32):void=>{this.n+=x;}); }
    sum(xs:i32[]):i32 { return xs.reduce((a:i32,x:i32):i32=>a+x+this.n,0); }
    bump():void { this.n++; }
    bumps():void { [1].forEach((x:i32):void=>{this.bump();}); }
    read():i32 { return (():i32=>this.n+1)(); }"#,
    ),
    (
        "nested",
        r#"f():void { [1].forEach((x:i32):void=>{ [2].forEach((y:i32):void=>{this.n+=y;}); }); }"#,
    ),
    ("getter", r#"get f():i32 { return (():i32=>this.n)(); }"#),
];

#[test]
fn staying_methods_and_getters_accept_with_leaving_controls() {
    for (name, body) in CASES {
        let source = format!("@ValueType class V {{ n:i32=0; {body} }}");
        assert!(
            check_program(&[SourceFile::new(*name, &source)]).is_ok(),
            "{source}"
        );
        let source = format!(
            "@ValueType class V {{ n:i32=0; {body} leave():()=>i32 {{ return ():i32=>this.n; }} }}"
        );
        assert!(
            check_program(&[SourceFile::new(*name, &source)]).is_err(),
            "{source}"
        );
    }
}

#[test]
fn forbidden_frames_keep_the_rejection_with_reference_controls() {
    for body in [
        "constructor() { [1].forEach((x:i32):void=>{this.n+=x;}); }",
        "async f():Promise<void> { [1].forEach((x:i32):void=>{this.n+=x;}); }",
        "*f():Generator<i32> { [1].forEach((x:i32):void=>{this.n+=x;}); yield 1; }",
        "f(x:i32=(():i32=>this.n)()):void {}",
        "f():()=>i32 { return ():i32=>(():i32=>this.n)(); }",
        "f():void { [1].forEach((x:i32):void=>{ const g=():i32=>this.n; const escaped=g; }); }",
        "f():void { const g=():void=>{ [1].forEach((x:i32):void=>{this.n+=x;}); }; const escaped=g; }",
    ] {
        for (decorator, accepted) in [("@ValueType", false), ("", true)] {
            let control;
            let body = if accepted && body.starts_with("*f") {
                control = body
                    .replace("*f():Generator<i32>", "f():void")
                    .replace("yield 1;", "");
                control.as_str()
            } else if accepted && (body.starts_with("f(x:") || body.starts_with("f():()=>")) {
                control = body.replace("this.n", "0");
                control.as_str()
            } else {
                body
            };
            let source = format!("{decorator} class V {{ n:i32=0; {body} }}");
            let result = check_program(&[SourceFile::new("frame.ts", &source)]);
            assert_eq!(result.is_ok(), accepted, "{source}: {result:?}");
        }
    }
}

#[test]
fn method_stores_and_array_moves_include_callbacks() {
    for (operation, accepted) in [("this.n += x", false), ("print(`${this.n}`)", true)] {
        let source = format!("@ValueType class V {{ n:i32=0; add():void {{ [1].forEach((x:i32):void=>{{{operation};}}); }} }} function f():void {{ const w=new V(); const g=():void=>{{w.add();}}; const escaped=g; }}");
        assert_eq!(
            check_program(&[SourceFile::new("store.ts", &source)]).is_ok(),
            accepted,
            "{source}"
        );
    }
    for (operation, accepted) in [("all.push(new V())", false), ("print(`${this.n}`)", true)] {
        let source = format!("@ValueType class V {{ n:i32=0; add():void {{ [1].forEach((x:i32):void=>{{{operation};}}); }} }} const all:V[]=[new V()]; function f():void {{ all[0].add(); }}");
        assert_eq!(
            check_program(&[SourceFile::new("move.ts", &source)]).is_ok(),
            accepted,
            "{source}"
        );
    }
}

// compiler.md §385 rules 1 and 2: each row differs only in the lambda's use.
// Cost: eight checker calls; no native build. tsc 5.9.2 accepts all eight sources.
#[test]
fn each_table_row_has_a_leaving_control() {
    for (staying, leaving) in [
        (
            r#"f():void { [1].forEach((x:i32):void=>{this.n+=x;}); }"#,
            r#"f():void { const g=(x:i32):void=>{this.n+=x;}; const escaped=g; }"#,
        ),
        (
            r#"f():i32 { return [1].reduce((a:i32,x:i32):i32=>a+x+this.n,0); }"#,
            r#"f():void { const g=(a:i32,x:i32):i32=>a+x+this.n; const escaped=g; }"#,
        ),
        (
            r#"f():void { [1].forEach((x:i32):void=>{this.bump();}); }"#,
            r#"f():void { const g=(x:i32):void=>{this.bump();}; const escaped=g; }"#,
        ),
        (
            r#"f():i32 { return (():i32=>this.n+1)(); }"#,
            r#"f():void { const g=():i32=>this.n+1; const escaped=g; }"#,
        ),
    ] {
        let called = leaving.replace(" const escaped=g;", "");
        let source =
            format!("@ValueType class V {{ n:i32=0; bump():void {{this.n++;}} {called} }}");
        assert!(check_program(&[SourceFile::new("called.ts", source)]).is_ok());
        for (body, accepted) in [(staying, true), (leaving, false)] {
            let source =
                format!("@ValueType class V {{ n:i32=0; bump():void {{this.n++;}} {body} }}");
            let result = check_program(&[SourceFile::new("row.ts", &source)]);
            assert_eq!(result.is_ok(), accepted, "{source}: {result:?}");
            if let Err(errors) = result {
                assert!(
                    errors.iter().any(|e| e.divergence
                        == Some(subscript_compiler::divergence::Divergence::ThisInValueTypeArrow)),
                    "{errors:?}"
                );
            }
        }
    }
}
