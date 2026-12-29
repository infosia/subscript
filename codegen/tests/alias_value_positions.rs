//! §437 rules 1 through 5: string and alias positions have equal verdicts and output.
//! Cost: parity uses 90 checker calls and 66 interpreter calls, measured 0.14 s in debug.
//! File data adds three checker calls. Accept entries add two checker and two interpreter calls.
//! Literal coalescing adds six checker calls and four interpreter calls.
//! File data uses checker parity because execution requires host file callbacks.
//! Nullable parity adds 168 checker calls and 156 interpreter calls, measured 0.37 s in debug.
//! Producer parity adds one run per tier. Rejection parity adds six checker calls.
use subscript_codegen::interpreter::interpret;
use subscript_codegen::lir::lower_module;
use subscript_compiler::{check_program, SourceFile};

#[test]
fn string_and_alias_positions_agree() {
    let start = std::time::Instant::now();
    let positions = [
        "for(const c of a) print(c);",
        "print([...a].join(\"|\"));",
        "print([\"q\", ...a, \"z\"].join(\"|\"));",
        "print(Array.from(a).join(\"|\"));",
        "for(const c of new Set<string>(a)) print(c);",
        "print(new Error(a).message);",
        "const v = b ? a : s; print(v);",
        "const v = b ? s : a; print(v);",
        "const v = n ?? s; print(v);",
        "print([a,s].join(\"|\"));",
        "const f = () => b ? a : s; print(f());",
        "print(`${a < s}`);",
        "print(`${a > s}`);",
        "print(a[0]);",
        "let x: i32 = 0; x += a;",
    ];
    for alias in ["string", "\"ab\" | \"héllo\"", "CEnum<{ab:3; \"héllo\":7}>"] {
        for body in positions {
            let program = |ty| {
                format!("type A = {ty}; function f(a:A,n:A|null,b:boolean,s:string):void {{ {body} }} export function main():void {{ f(\"héllo\",null,true,\"tail\"); }}")
            };
            let run = |ty| match check_program(&[SourceFile::new("test.ts", program(ty))]) {
                Ok(hir) => Ok(interpret(&lower_module(&hir).expect("lower")).expect("interpret")),
                Err(ds) => Err(ds[0].code),
            };
            assert_eq!(run("string"), run(alias), "{alias}: {body}");
        }
    }
    eprintln!("alias value parity: {:?}", start.elapsed());
}

#[test]
fn file_text_data_accepts_aliases() {
    use subscript_compiler::{check_program_with, CheckOptions};
    let mut options = CheckOptions::default();
    options.enabled_modules.push("node:fs/promises".to_owned());
    for ty in ["string", "\"ab\" | \"héllo\"", "CEnum<{ab:3; \"héllo\":7}>"] {
        let source = format!("import {{writeFile}} from \"node:fs/promises\"; type A={ty}; export async function main():Promise<void> {{ const value:A=\"héllo\"; await writeFile(\"text.txt\",value); }}");
        check_program_with(&[SourceFile::new("test.ts", source)], &options)
            .unwrap_or_else(|diagnostics| panic!("{ty}: {diagnostics:?}"));
    }
}

#[test]
fn accept_entries_match_the_interpreter() {
    for (source, expected) in [
        (
            include_str!("../../corpus/accept/a604-alias-string-values.ts"),
            include_str!("../../corpus/accept/a604-alias-string-values.expected"),
        ),
        (
            include_str!("../../corpus/accept/a605-alias-string-values.ts"),
            include_str!("../../corpus/accept/a605-alias-string-values.expected"),
        ),
    ] {
        let hir = check_program(&[SourceFile::new("test.ts", source)]).expect("check");
        let output = interpret(&lower_module(&hir).expect("lower")).expect("interpret");
        assert_eq!(output, expected.as_bytes());
    }
}

#[test]
fn coalesce_literals_keep_or_widen_the_type() {
    for alias in ["\"ab\" | \"héllo\"", "CEnum<{ab:3; \"héllo\":7}>"] {
        for (literal, expected_type) in [("ab", "A"), ("zz", "string")] {
            let source = format!("type A={alias}; function pick():A|null {{ return null; }} export function main():void {{ const out=pick() ?? \"{literal}\"; const typed:{expected_type}=out; print(typed); }}");
            let hir =
                check_program(&[SourceFile::new("test.ts", source)]).expect("check inferred type");
            assert_eq!(
                interpret(&lower_module(&hir).expect("lower")).expect("interpret"),
                format!("{literal}\n").as_bytes()
            );
            if expected_type == "string" {
                let source = format!("type A={alias}; function pick():A|null {{ return null; }} export function main():void {{ const out=pick() ?? \"{literal}\"; const typed:A=out; }}");
                assert!(check_program(&[SourceFile::new("test.ts", source)]).is_err());
            }
        }
    }
}

#[test]
fn nullable_alias_places_agree() {
    let start = std::time::Instant::now();
    let places = [
        "print(show(n));",
        "const v:string|null=n; print(show(v));",
        "let v:string|null=null; v=n; print(show(v));",
        "const v=():string|null=>n; print(show(v()));",
        "const xs:(string|null)[]=[n]; print(show(xs[0]));",
        "const xs=[n,rs()]; print(show(xs[0]));",
        "const xs:(string|null)[]=[]; xs.push(n); print(show(xs[0]));",
        "const xs:(string|null)[]=[null]; xs.fill(n); print(show(xs[0]));",
        "const m=new Map<string,string|null>(); m.set(\"k\",n); for(const v of m.values()) print(show(v));",
        "const xs=new Set<string|null>(); xs.add(n); for(const v of xs) print(show(v));",
        "const xs:(string|null)[]=[null]; xs[0]=n; print(show(xs[0]));",
        "const h=new H(); h.v=n; print(show(h.v));",
        "const v=true?n:rs(); print(show(v));",
        "print(n===rs()?\"yes\":\"no\"); print(rs()!==n?\"yes\":\"no\");",
    ];
    for alias in ["\"x\"|\"y\"", "CEnum<{x:3;y:7}>"] {
        for value in ["null", "\"x\"", "\"y\""] {
            for body in places {
                let run = |ty| {
                    let source=format!("type A={ty}; function rs():string {{return \"x\";}} function show(s:string|null):string {{return s ?? \"N\";}} class H {{v:string|null=null;}} function test(n:A|null):void {{{body}}} export function main():void {{test({value});}}");
                    match check_program(&[SourceFile::new("test.ts", source)]) {
                        Ok(hir) => {
                            Ok(interpret(&lower_module(&hir).expect("lower")).expect("interpret"))
                        }
                        Err(ds) => {
                            assert!(body.contains("new Set<string|null>"), "{body}: {ds:?}");
                            Err(ds[0].code)
                        }
                    }
                };
                assert_eq!(run("string"), run(alias), "{alias}: {value}: {body}");
            }
        }
    }
    eprintln!(
        "nullable parity (168 checks, 156 interpreter runs): {:?}",
        start.elapsed()
    );
}

#[test]
fn nullable_rejected_positions_agree() {
    for body in ["print(`${n}`);", "print(\"q\"+n);", "const s:string=n;"] {
        let code = |ty| {
            let source=format!("type A={ty}; function f(n:A|null):void {{{body}}} export function main():void {{}}");
            check_program(&[SourceFile::new("test.ts", source)]).expect_err("reject")[0].code
        };
        assert_eq!(code("string"), code("\"x\"|\"y\""), "{body}");
    }
}

#[test]
fn nullable_conversion_evaluates_the_producer_once() {
    let source = r#"type A="x"|"y"; let calls:i32=0;
function pn():A|null {calls+=1;return calls===1?null:"y";}
function show(v:string|null):void {print(v ?? "N");}
export function main():void {show(pn());show(pn());print(`${calls}`);}"#;
    let files = [SourceFile::new("test.ts", source)];
    let hir = check_program(&files).expect("check");
    assert_eq!(
        interpret(&lower_module(&hir).expect("lower")).expect("interpret"),
        b"N\ny\n2\n"
    );
    assert_eq!(
        subscript_codegen::run_jit(&files).expect("JIT"),
        b"N\ny\n2\n"
    );
    assert_eq!(
        subscript_codegen::run_c_aot(&files).expect("ship"),
        b"N\ny\n2\n"
    );
}

// Cost: 846 checker calls and 777 interpreter runs; measured 2.014 s in debug.
#[test]
fn joined_operands_match_string_controls() {
    let start = std::time::Instant::now();
    let operands = [
        "a()",
        "n1()",
        "n0()",
        "s()",
        "sn(true)",
        "sn(false)",
        "null",
        "\"x\"",
    ];
    for (consumer, expected) in [
        ("conditional", 63),
        ("??", 32),
        ("array", 41),
        ("===", 58),
        ("==", 58),
        ("assignment", 7),
    ] {
        let mut accepted = 0;
        let mut compared = [0; 2];
        for l in operands {
            let rights: &[&str] = if consumer == "assignment" {
                &operands[..1]
            } else {
                &operands
            };
            for r in rights {
                let expression = match consumer {
                    "conditional" => format!("true ? {l} : {r}"),
                    "??" => format!("{l} ?? {r}"),
                    "array" => format!("[{l},{r}][0]"),
                    "assignment" => format!("p = {l}"),
                    op => format!("{l} {op} {r}"),
                };
                let run = |ty| {
                    let text = format!("type A={ty}; function a():A{{return \"x\";}} function n1():A|null{{return \"y\";}} function n0():A|null{{return null;}} function s():string{{return \"q\";}} function sn(b:boolean):string|null{{return b?\"t\":null;}} export function main():void{{let p:string|null=null; const z={expression}; print(JSON.stringify(z));}}");
                    check_program(&[SourceFile::new("test.ts", text)])
                        .map(|h| interpret(&lower_module(&h).expect("lower")).expect("interpret"))
                        .map_err(|ds| ds[0].code)
                };
                if let Ok(control) = run("string") {
                    accepted += 1;
                    for (index, alias) in
                        ["\"x\"|\"y\"", "CEnum<{x:3;y:7}>"].into_iter().enumerate()
                    {
                        assert_eq!(run(alias), Ok(control.clone()), "{alias}: {expression}");
                        compared[index] += 1;
                    }
                }
            }
        }
        assert_eq!(accepted, expected, "{consumer}: accepted controls");
        assert_eq!(compared, [expected; 2], "{consumer}: compared forms");
        eprintln!("{consumer}: {accepted} controls, {compared:?} comparisons");
    }
    eprintln!("joined operands: {:?}", start.elapsed());
}

// Cost: 56 checker calls; measured 0.116 s in debug.
#[test]
fn literal_members_guard_nullable_comparisons() {
    let start = std::time::Instant::now();
    for alias in ["\"x\"|\"y\"", "CEnum<{x:3;y:7}>"] {
        for ty in ["A", "A|null"] {
            for (literal, accepts) in [("x", true), ("typo", false)] {
                for expression in [
                    format!("p === \"{literal}\""),
                    format!("\"{literal}\" !== p"),
                    format!("h.p === \"{literal}\""),
                    format!("n1() == \"{literal}\""),
                    format!("a() == \"{literal}\""),
                    format!("\"{literal}\" == n1()"),
                    "k != n1()".to_owned(),
                ] {
                    let text = format!("type A={alias}; class H{{p:{ty}=\"x\";}} function a():A{{return \"x\";}} function n1():A|null{{return \"y\";}} function f(p:{ty}):void{{const k=\"{literal}\"; const h=new H(); print(`${{{expression}}}`);}} export function main():void{{f(\"x\");}}");
                    let result = check_program(&[SourceFile::new("test.ts", text)]);
                    if accepts {
                        result.expect(&expression);
                    } else {
                        let errors = result.expect_err(&expression);
                        assert_eq!(errors.len(), 1, "{expression}: {errors:?}");
                        assert_eq!(
                            errors[0].code,
                            subscript_compiler::RuleCode::S100,
                            "{expression}"
                        );
                    }
                }
            }
        }
    }
    eprintln!("literal member guards: {:?}", start.elapsed());
}

// Cost: 40 checker calls and interpreter runs; measured 0.18 s in debug.
#[test]
fn assignment_values_match_string_controls() {
    let start = std::time::Instant::now();
    let uses = [
        "sh(p=n());",
        "sh(g=n());",
        "sh(h.v=n());",
        "sh(xs[0]=n());",
        "sh(p=q=n());",
        "sh(h.v=h.w=n());",
        "const f=()=>p=n(); sh(f());",
        "if((p=n())===s()) print(\"equal\");",
        "switch(p=n()){case \"y\":print(\"case\");break;default:print(\"other\");}",
        "sh(h.set(n()));",
    ];
    for alias in ["\"x\"|\"y\"", "CEnum<{x:3;y:7}>"] {
        for body in uses {
            let run = |ty| {
                let source = format!("type A={ty}; let g:string|null=null; function n():A|null{{return \"y\";}} function s():string{{return \"y\";}} function sh(v:string|null):void{{print(v??\"none\");}} class H{{v:string|null=null;w:string|null=null;set(v:A|null):string|null{{return this.v=this.w=v;}}}} export function main():void{{let p:string|null=null;let q:string|null=null;const h=new H();const xs:Array<string|null>=[null];{body}}}");
                let hir = check_program(&[SourceFile::new("test.ts", source)]).expect("check");
                interpret(&lower_module(&hir).expect("lower")).expect("interpret")
            };
            assert_eq!(run(alias), run("string"), "{alias}: {body}");
        }
    }
    eprintln!("assignment values: {:?}", start.elapsed());
}

// Cost: 24 checker calls and interpreter runs; measured 0.097 s in debug.
#[test]
fn optional_chain_fallbacks_match_string_controls() {
    let start = std::time::Instant::now();
    for alias in ["\"x\"|\"y\"", "CEnum<{x:3;y:7}>"] {
        for member in ["o", "k", "method()"] {
            for present in [false, true] {
                let run = |ty| {
                    let source = format!("type A={ty}; class H{{o:A|null=\"y\";k:A=\"x\";method():A{{return \"y\";}}}} function get(b:boolean):H|null{{return b?new H():null;}} export function main():void{{print(get({present})?.{member}??\"none\");}}");
                    let hir = check_program(&[SourceFile::new("test.ts", source)]).expect("check");
                    interpret(&lower_module(&hir).expect("lower")).expect("interpret")
                };
                assert_eq!(run(alias), run("string"), "{alias}: {member}: {present}");
            }
        }
    }
    eprintln!("optional chain fallbacks: {:?}", start.elapsed());
}

// Cost: eight checker calls; measured 0.023 s in debug.
#[test]
fn contextual_conditional_reports_one_arm_error() {
    let start = std::time::Instant::now();
    for alias in ["\"x\"|\"y\"", "CEnum<{x:3;y:7}>"] {
        for body in [
            "const z:A=b?a():s();",
            "let z:A=\"x\";z=b?a():s();",
            "take(b?a():s());",
            "const f=():A=>b?a():s();",
        ] {
            let source = format!("type A={alias};function a():A{{return \"x\";}}function s():string{{return \"q\";}}function take(v:A):void{{}}function test(b:boolean):void{{{body}}}export function main():void{{}}");
            let diagnostics =
                check_program(&[SourceFile::new("test.ts", source)]).expect_err("reject");
            assert_eq!(diagnostics.len(), 1, "{alias}: {body}: {diagnostics:?}");
            assert!(diagnostics[0].message.contains("the else branch"));
        }
    }
    eprintln!("contextual arm diagnostics: {:?}", start.elapsed());
}
