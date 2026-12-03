//! Test file cost (debug): 112 checker calls, measured 0.08 s; no native build.
//! Capture decisions for called lambdas (compiler.md §387 rules 3 to 5 and 11).
//! The tsc column records measured 5.9.2 results.

use subscript_compiler::{check_program, RuleCode, SourceFile};

// Each pair changes the use or the stability of the same binding.
const ROWS: &[(&str, &str, bool, bool)] = &[
    // compiler.md §398 rule 3: the cursor keeps the null fact; tsc reports TS2339.
    ("linked_list_null_copy_rejected", "class Node2 { v: i32; next: Node2 | null = null; constructor(v: i32) { this.v = v; } }\nexport function main(): void {\n  let head: Node2 | null = null;\n  let size: i32 = 0;\n  const push = (v: i32): void => { const n = new Node2(v); n.next = head; head = n; size++; };\n  push(1); push(2); push(3);\n  let s: string = \"\";\n  let cur = head;\n  while (cur !== null) { s = `${s}${cur.v}`; cur = cur.next; }\n  print(`${s} ${size}`);\n}\n", false, false),
    ("linked_list_asserted_null_control", "class Node2 { v: i32; next: Node2 | null = null; constructor(v: i32) { this.v = v; } }\nexport function main(): void {\n  let head: Node2 | null = null as Node2 | null;\n  let size: i32 = 0;\n  const push = (v: i32): void => { const n = new Node2(v); n.next = head; head = n; size++; };\n  push(1); push(2); push(3);\n  let s: string = \"\";\n  let cur = head;\n  while (cur !== null) { s = `${s}${cur.v}`; cur = cur.next; }\n  print(`${s} ${size}`);\n}\n", true, true),

    ("writer_later", "function f():()=>i32 { let n:i32=0; const g=():void=>{n++;}; g(); return ():i32=>n; }", false, true),
    ("writer_inline", "function f():()=>i32 { let n:i32=0; (():void=>{n++;})(); return ():i32=>n; }", true, true),
    ("counted_stable", "async function work():Promise<i32> { return 7; } async function f():Promise<void> { let h:Promise<i32>=work(); print(`${await h}`); h=work(); const g=():Promise<i32>=>h; print(`${await g()}`); }", true, true),
    ("counted_later", "async function work():Promise<i32> { return 7; } async function f():Promise<void> { let h:Promise<i32>=work(); print(`${await h}`); const g=():Promise<i32>=>h; h=work(); print(`${await g()}`); print(`${await h}`); }", false, true),
    ("counter_stable", "function f():void { for(let i:i32=0;i<2;i++){const g=():i32=>i; print(`${g()}`);} }", true, true),
    ("called", "function f():i32 { let n:i32=0; const g=():void=>{n++;}; g(); return n; }", true, true),
    ("returned", "function f():()=>void { let n:i32=0; const g=():void=>{n++;}; return g; }", false, true),
    ("stable", "function f():i32 { let n:i32=0; n=1; const g=():i32=>n; return g(); }", true, true),
    ("later", "function f():i32 { let n:i32=0; const g=():i32=>n; n=1; return g(); }", true, true),
    ("loop_variable", "function f():void { for(let n of [1]) { const g=():void=>{n=2;}; g(); } }", false, true),
    ("loop_copy", "function f():void { for(const n of [1]) { const g=():i32=>n; g(); } }", true, true),
    ("path", "@ValueType class V { n:i32=0; } function f():void { const v=new V(); const g=():void=>{v.n++;}; g(); }", true, true),
    ("path_returned", "@ValueType class V { n:i32=0; } function f():()=>void { const v=new V(); const g=():void=>{v.n++;}; return g; }", false, true),
    ("receiver", "@ValueType class V { n:i32=0; f():void { const g=():void=>{this.n++;}; g(); } }", true, true),
    ("receiver_returned", "@ValueType class V { n:i32=0; f():()=>void { const g=():void=>{this.n++;}; return g; } }", false, true),
    ("builtin", "function f():void { let n:i32=0; const g=():void=>{n++;}; [1].forEach((x:i32):void=>{g();}); }", true, true),
    ("user_method", "class Bag { forEach(cb:()=>void):void { cb(); } } function f():void { let n:i32=0; const g=():void=>{n++;}; new Bag().forEach(():void=>{g();}); }", false, true),
    ("dependency_builtin", "function f():void { let n:i32=0; const g=():void=>{n++;}; const h=():void=>{g();}; [1].forEach((x:i32):void=>{h();}); }", true, true),
    ("dependency_user", "class Bag { forEach(cb:()=>void):void { cb(); } } function f():void { let n:i32=0; const g=():void=>{n++;}; const h=():void=>{g();}; new Bag().forEach(():void=>{h();}); }", false, true),
    ("call_write", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const clear=():void=>{a=null;}; if(a===null){return 0;} clear(); return a.x; }", false, true),
    ("call_read", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const read=():void=>{if(a!==null){print(`${a.x}`);}}; if(a===null){return 0;} read(); const n:i32=a.x; a=null; return n; }", true, true),
    ("call_chain", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const clear=():void=>{a=null;}; const second=():void=>{clear();}; const third=():void=>{second();}; if(a===null){return 0;} third(); return a.x; }", false, true),
    ("call_loop", "class A { x:i32=1; } function mk():A|null{return new A();} function f():void { let a:A|null=mk(); const clear=():void=>{a=null;}; if(a===null){return;} for(let i:i32=0;i<2;i++){ print(`${a.x}`); clear(); } }", false, true),
    ("call_condition", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const clear=():boolean=>{a=null; return true;}; if(a!==null && clear()){return a.x;} return 0; }", false, true),
    ("literal_keeps_fact", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); if(a===null){return 0;} const clear=():void=>{a=null;}; const n:i32=a.x; clear(); return n; }", true, true),
    ("call_null_fact", "class A { x:i32=1; } function f():i32 { let a:A|null=null; const set=():void=>{a=new A();}; set(); if(a!==null){return a.x;} return 0; }", false, false),
    ("call_no_assignment", "function f():i32 { let x:i32; const set=():void=>{x=1;}; set(); return x; }", false, false),

    ("chain_reader", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const clear=():void=>{if(a!==null){print(`${a.x}`);}}; const second=():void=>{clear();}; const third=():void=>{second();}; if(a===null){return 0;} third(); const n:i32=a.x; a=null; return n; }", true, true),
    ("reverse_chain", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const third=():void=>{second();}; const second=():void=>{clear();}; const clear=():void=>{a=null;}; if(a===null){return 0;} third(); return a.x; }", false, true),
    ("recursive_writer", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const clear=(n:i32):void=>{if(n>0){clear(n-1);} a=null;}; if(a===null){return 0;} clear(1); return a.x; }", false, true),
    ("recursive_reader", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const read=(n:i32):void=>{if(n>0){read(n-1);} if(a!==null){print(`${a.x}`);}}; if(a===null){return 0;} read(1); const n:i32=a.x; a=null; return n; }", true, true),
    ("loop_reader", "class A { x:i32=1; } function mk():A|null{return new A();} function f():void { let a:A|null=mk(); const read=():void=>{if(a!==null){print(`${a.x}`);}}; if(a===null){return;} for(let i:i32=0;i<2;i++){ print(`${a.x}`); read(); } a=null; }", true, true),
    ("condition_reader", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const read=():boolean=>{return a!==null;}; if(a!==null && read()){const n:i32=a.x; a=null; return n;} return 0; }", true, true),
    ("assigned_before_literal", "function f():i32 { let n:i32; n=1; const read=():i32=>n; return read(); }", true, true),
    ("assigned_after_literal", "function f():i32 { let n:i32; const read=():i32=>n; n=1; return read(); }", false, true),
    ("null_assertion", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=null as A|null; const set=():void=>{a=new A();}; set(); if(a!==null){return a.x;} return 0; }", true, true),
    ("assigned_then_call", "function f():i32 { let x:i32=0; const set=():void=>{x=1;}; set(); return x; }", true, true),
    ("call_then_test", "class A { x:i32=1; } function mk():A|null{return new A();} function f():i32 { let a:A|null=mk(); const clear=():void=>{a=null;}; clear(); if(a!==null){return a.x;} return 0; }", true, true),


    ("parenthesized_call_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; (g)(); }", true, true),
    ("parenthesized_call_reader", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{print(`${n}`);}; (g)(); }", true, true),
    ("argument_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; keep(g); }", false, true),
    ("argument_reader", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{print(`${n}`);}; keep(g); }", true, true),
    ("copied_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; const h=g; h(); }", false, true),
    ("copied_reader", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{print(`${n}`);}; const h=g; h(); }", true, true),
    ("stored_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; const hs:(()=>void)[]=[g]; hs[0](); }", false, true),
    ("stored_reader", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{print(`${n}`);}; const hs:(()=>void)[]=[g]; hs[0](); }", true, true),
    ("template_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; print(`${g}`); }", false, true),
    ("optional_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; g?.(); }", false, true),
    ("member_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; g.call(null); }", false, true),
    ("called_nested_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; const h=():void=>{g();}; h(); }", true, true),
    ("called_nested_reader", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{print(`${n}`);}; const h=():void=>{g();}; h(); }", true, true),
    ("immediate_nested_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; (():void=>{g();})(); }", true, true),
    ("immediate_nested_reader", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{print(`${n}`);}; (():void=>{g();})(); }", true, true),
    ("leaving_nested_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; const h=():void=>{g();}; keep(h); }", false, true),
    ("leaving_nested_reader", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{print(`${n}`);}; const h=():void=>{g();}; keep(h); }", true, true),
    ("builtin_named_writer", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{n++;}; [1].forEach(g); }", false, true),
    ("builtin_named_reader", "function keep(cb:()=>void):()=>void{return cb;} function f():void { let n:i32=0; const g=():void=>{print(`${n}`);}; [1].forEach(g); }", true, true),
];

#[test]
fn capture_decisions_have_controls() {
    for (name, source, accepted, _tsc_accepts) in ROWS {
        let result = check_program(&[SourceFile::new("called.ts", *source)]);
        assert_eq!(result.is_ok(), *accepted, "{name}: {result:?}");
        if let Ok(module) = &result {
            if matches!(
                *name,
                "stable" | "later" | "counted_stable" | "counter_stable"
            ) {
                let text = format!("{module:?}");
                let binding = match *name {
                    "counted_stable" => "h",
                    "counter_stable" => "i",
                    _ => "n",
                };
                let needle = format!("Capture {{ name: \"{binding}\"");
                let capture = text.split(&needle).nth(1).expect("capture of the binding");
                assert_eq!(
                    capture.contains("by_reference: true"),
                    *name == "later",
                    "{name}: {capture}"
                );
            }
        }
        if *name == "writer_later" {
            assert!(result.as_ref().err().is_some_and(|diagnostics| diagnostics
                .iter()
                .any(|d| d.message.contains("in a function that can run later"))));
        }
        if let Err(diagnostics) = result {
            if matches!(
                *name,
                "call_write" | "call_chain" | "call_loop" | "call_condition"
            ) {
                assert!(
                    diagnostics
                        .iter()
                        .filter(|d| d.code == RuleCode::S011)
                        .all(|d| d.divergence.is_some()),
                    "{name}: {diagnostics:?}"
                );
            }
            assert!(
                diagnostics.iter().any(|d| d.code
                    == if matches!(*name, "call_no_assignment" | "assigned_after_literal") {
                        RuleCode::S100
                    } else if name.starts_with("call_")
                        || matches!(
                            *name,
                            "reverse_chain" | "recursive_writer" | "linked_list_null_copy_rejected"
                        )
                    {
                        RuleCode::S011
                    } else if *name == "receiver_returned" {
                        RuleCode::S100
                    } else {
                        RuleCode::S009
                    }),
                "{name}: {diagnostics:?}"
            );
        }
    }
}

// compiler.md §387 rule 7a. Cost: 22 checker calls; no native build.
// tsc 5.9.2 accepts all 20 shadow rows and both sibling-block rows.
#[test]
fn shadowed_calls_require_another_inner_name() {
    for (name, block) in [
        ("before", "{let a:i32=0; clear(); print(`${a}`);}"),
        ("after", "{clear(); let a:i32=0; print(`${a}`);}"),
        (
            "loop",
            "for(let i:i32=0;i<2;i++){clear(); let a:i32=0; print(`${a}`);}",
        ),
        (
            "lambda",
            "const second=():void=>{clear(); let a:i32=0; print(`${a}`);}; second();",
        ),
        (
            "parameter",
            "const second=(a:i32):void=>{clear(); print(`${a}`);}; second(0);",
        ),
        ("catch", "try {throw new Error(\"x\");} catch(a) {clear();}"),
        ("for_head", "for(let a:i32=0;a<1;a++){clear();}"),
        ("for_of", "for(const a of [1]){clear();}"),
        ("pattern", "{const [a]=[1]; clear(); print(`${a}`);}"),
        (
            "object_pattern",
            "{const {x:a}=new A(); clear(); print(`${a}`);}",
        ),
    ] {
        for rejected in [true, false] {
            let block = if rejected {
                block.to_string()
            } else {
                block
                    .replace("let a", "let inner")
                    .replace("const a", "const inner")
                    .replace("(a:i32)", "(inner:i32)")
                    .replace("catch(a)", "catch(inner)")
                    .replace("[a]", "[inner]")
                    .replace("x:a", "x:inner")
                    .replace("${a}", "${inner}")
                    .replace("a<1;a++", "inner<1;inner++")
            };
            let source = format!("class A {{x:i32=1;}} function f():void {{let a:A|null=new A(); const clear=():void=>{{a=null;}}; {block} }}");
            let result = check_program(&[SourceFile::new("shadow.ts", source)]);
            assert_eq!(result.is_err(), rejected, "{name}: {result:?}");
            if let Err(diagnostics) = result {
                assert!(
                    diagnostics.iter().any(|d| d.code == RuleCode::S009
                        && d.message.contains("another name for the inner declaration")
                        && d.divergence.is_some()),
                    "{name}: {diagnostics:?}"
                );
            }
        }
    }
    for read in [false, true] {
        let source = format!("class A {{x:i32=1;}} function mk():A|null{{return new A();}} function f():void {{let a:A|null=mk(); const clear=():void=>{{a=null;}}; if(a===null){{return;}} {{const a:i32=0; print(`${{a}}`);}} clear(); {} }}", if read {"print(`${a.x}`);"} else {""});
        let result = check_program(&[SourceFile::new("sibling.ts", source)]);
        assert_eq!(result.is_err(), read, "{result:?}");
        if let Err(diagnostics) = result {
            assert!(diagnostics.iter().any(|d| d.code == RuleCode::S011));
            assert!(!diagnostics.iter().any(|d| d.code == RuleCode::S009));
        }
    }
}

// compiler.md §387 rules 3, 6 and 11: declaration order keeps capture kinds.
#[test]
fn group_members_forward_reference_captures() {
    for (index, declarations) in [
        "const h=():void=>{g();}; const g=():void=>{n++;};",
        "const g=():void=>{n++;}; const h=():void=>{g();};",
    ]
    .into_iter()
    .enumerate()
    {
        let source = format!("function f():i32 {{let n:i32=0; {declarations} h(); return n;}}");
        let module = check_program(&[SourceFile::new("group.ts", source)]).expect("accepted group");
        fn visit(child: subscript_compiler::hir::HirChild<'_>, captures: &mut usize) {
            use subscript_compiler::hir::{ExprKind, HirChild};
            let children = match child {
                HirChild::Expr(e) => {
                    if let ExprKind::Lambda { captures: cs, .. } = &e.kind {
                        for c in cs.iter().filter(|c| c.name == "n") {
                            assert!(c.by_reference, "{c:?}");
                            *captures += 1;
                        }
                    }
                    e.children()
                }
                HirChild::Stmt(s) => s.children(),
            };
            for child in children {
                visit(child, captures);
            }
        }
        let mut captures = 0;
        for f in &module.functions {
            for s in &f.body {
                visit(subscript_compiler::hir::HirChild::Stmt(s), &mut captures);
            }
        }
        // The reverse order captures `g` by value in `h`; it needs no group.
        assert_eq!(captures, if index == 0 { 2 } else { 1 });
        let leaving = format!("function f():()=>void {{let n:i32=0; {declarations} return h;}}");
        let errors =
            check_program(&[SourceFile::new("leaving.ts", leaving)]).expect_err("leaving group");
        assert!(errors.iter().any(|d| d.code == RuleCode::S009));
    }
}

// compiler.md §387 rules 6 and 7. Cost: 24 checker calls, no native build.
#[test]
fn staying_calls_end_transitive_write_facts() {
    for invocation in [
        "[1].forEach((x:i32):void=>{clear();});",
        "(():void=>{clear();})();",
        "[1,2].sort((x:i32,y:i32):i32=>{clear();return x-y;});",
        "[1].forEach((x:i32):void=>{both();});",
        "[1].forEach((x:i32):void=>{(():void=>{clear();})();});",
        "const m=new Map<i32,i32>();m.set(1,1);m.forEach((v:i32,k:i32):void=>{clear();});",
        "for(let i:i32=0;i<2;i++){print(`${a.x}`);[1].forEach((x:i32):void=>{clear();});}",
        "[1].forEach((x:i32):void=>{[1].forEach((y:i32):void=>{clear();});});",
    ] {
        for (body, accepted) in [
            ("a=null;", false),
            ("if(a!==null){print(`${a.x}`);}", true),
            ("b=null;", true),
        ] {
            let text=format!("class A{{x:i32=1;}} function mk():A|null{{return new A();}} function f():void{{let a:A|null=mk();let b:A|null=mk();const clear=():void=>{{{body}}};const both=():void=>{{clear();}};if(a===null){{return;}}{invocation}print(`${{a.x}}`);}}");
            let result = check_program(&[SourceFile::new("staying.ts", text)]);
            assert_eq!(result.is_ok(), accepted, "{invocation}: {result:?}");
            if let Err(errors) = result {
                assert!(
                    errors.iter().any(|e| e.code == RuleCode::S011),
                    "{errors:?}"
                );
            }
        }
    }
}

// compiler.md §387 rule 7. Cost: three checker calls, no native build.
#[test]
fn a_staying_call_ends_a_string_fact() {
    for (body, accepted) in [
        ("s=null;", false),
        ("print(`${s}`);", true),
        ("other=null;", true),
    ] {
        let text=format!("function f():void{{let s:string|null=\"abc\";let other:string|null=\"x\";const clear=():void=>{{{body}}};if(s!==null){{(():void=>{{clear();}})();print(`${{s.length}}`);}}}}");
        let result = check_program(&[SourceFile::new("string.ts", text)]);
        assert_eq!(result.is_ok(), accepted, "{result:?}");
        if let Err(errors) = result {
            assert!(errors.iter().any(|e| e.code == RuleCode::S011));
        }
    }
}
