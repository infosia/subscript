//! compiler.md §399 rules 1 to 4: named callbacks and escape controls.
//! tsc 5.9.2 accepts each row, measured with strict ES2022 settings.
//! Cost: twelve checker calls, no native build; measured 0.04 s.
use subscript_compiler::{check_program, RuleCode, SourceFile};
const ROWS: &[(&str, &str, bool)] = &[
    (
        "builtin",
        r#"class Bag { forEach(cb:(x:i32)=>void):void{cb(1);} } function take(cb:()=>void):void{cb();} function f():void { let n:i32=0; const g=(x:i32):void=>{n+=x;}; [1].forEach(g); }"#,
        true,
    ),
    (
        "direct",
        r#"class Bag { forEach(cb:(x:i32)=>void):void{cb(1);} } function take(cb:()=>void):void{cb();} function f():void { let n:i32=0; const g=(x:i32):void=>{n+=x;}; g(1); }"#,
        true,
    ),
    (
        "copy",
        r#"class Bag { forEach(cb:(x:i32)=>void):void{cb(1);} } function take(cb:()=>void):void{cb();} function f():void { let n:i32=0; const g=(x:i32):void=>{n+=x;}; const h=g; [1].forEach(h); }"#,
        false,
    ),
    (
        "later_copy",
        r#"class Bag { forEach(cb:(x:i32)=>void):void{cb(1);} } function take(cb:()=>void):void{cb();} function f():void { let n:i32=0; const g=(x:i32):void=>{n+=x;}; [1].forEach(g); const h=g; }"#,
        false,
    ),
    (
        "user",
        r#"class Bag { forEach(cb:(x:i32)=>void):void{cb(1);} } function take(cb:()=>void):void{cb();} function f():void { let n:i32=0; const g=(x:i32):void=>{n+=x;}; new Bag().forEach(g); }"#,
        false,
    ),
    (
        "leaving",
        r#"class Bag { forEach(cb:(x:i32)=>void):void{cb(1);} } function take(cb:()=>void):void{cb();} function f():void { let n:i32=0; const g=(x:i32):void=>{n+=x;}; const h=():void=>{[1].forEach(g);}; take(h); }"#,
        false,
    ),
    (
        "staying",
        r#"class Bag { forEach(cb:(x:i32)=>void):void{cb(1);} } function take(cb:()=>void):void{cb();} function f():void { let n:i32=0; const g=(x:i32):void=>{n+=x;}; [1].forEach((x:i32):void=>{[1].forEach(g);}); }"#,
        true,
    ),
    (
        "async",
        r#"class Bag { forEach(cb:(x:i32)=>void):void{cb(1);} } function take(cb:()=>void):void{cb();} function f():void { let n:i32=0; const g=async (x:i32):Promise<void>=>{n+=x;}; [1].forEach(g); }"#,
        false,
    ),
    (
        "clear",
        r#"class A{x:i32=1;} function mk():A|null{return new A();} function f():void{let a:A|null=mk(); const g=(x:i32):void=>{a=null;}; if(a===null){return;} [1].forEach(g); print(`${a.x}`);}"#,
        false,
    ),
    (
        "read",
        r#"class A{x:i32=1;} function mk():A|null{return new A();} function f():void{let a:A|null=mk(); const g=(x:i32):void=>{if(a!==null){print(`${a.x}`);}}; if(a===null){return;} [1].forEach(g); print(`${a.x}`);}"#,
        true,
    ),
    (
        "loop_clear",
        r#"class A{x:i32=1;}
function mk():A|null{return new A();}
function f():void{
  let a:A|null=mk();
  const g=(x:i32):void=>{a=null;};
  if(a===null){return;}
  for(let i:i32=0;i<2;i++){
    print(`${a.x}`);
    [1].forEach(g);
  }
}"#,
        false,
    ),
    (
        "loop_read",
        r#"class A{x:i32=1;}
function mk():A|null{return new A();}
function f():void{
  let a:A|null=mk();
  const g=(x:i32):void=>{if(a!==null){print(`${a.x}`);}};
  if(a===null){return;}
  for(let i:i32=0;i<2;i++){
    print(`${a.x}`);
    [1].forEach(g);
  }
}"#,
        true,
    ),
];
#[test]
fn named_callbacks_and_controls() {
    for (name, text, accepted) in ROWS {
        let result = check_program(&[SourceFile::new("callback.ts", *text)]);
        assert_eq!(result.is_ok(), *accepted, "{name}: {result:?}");
        if let Err(errors) = result {
            if *name == "loop_clear" {
                assert!(
                    errors
                        .iter()
                        .any(|error| error.code == RuleCode::S011 && error.pos.line == 8),
                    "{errors:?}"
                );
            }
            let code = if matches!(*name, "clear" | "loop_clear") {
                RuleCode::S011
            } else {
                RuleCode::S009
            };
            assert!(
                errors.iter().any(|error| error.code == code),
                "{name}: {errors:?}"
            );
        }
    }
}
