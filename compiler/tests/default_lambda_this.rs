//! compiler.md §390 rules 1 to 4: defaults retain reference receivers.
//! Cost: 22 checker calls; measured 0.02 s; no native build.
use subscript_compiler::{check_program, SourceFile};

#[test]
fn reference_defaults_and_value_controls() {
    // Each source and control: tsc 5.9.2 accepts with the strict ES2022 flags.
    for declaration in [
        "run(f:()=>i32=():i32=>this.n):i32 { return f(); }",
        "keep(f:()=>i32=():i32=>this.n):()=>i32 { return f; }",
        "each(xs:i32[], f:(x:i32)=>void=(x:i32):void=>{this.n+=x;}):void { xs.forEach(f); }",
        "constructor(f:()=>i32=():i32=>this.n) { f(); }",
        "async later(f:()=>i32=():i32=>this.n):Promise<i32> { await Context.suspend(); return f(); }",
    ] {
        let source = format!("class H {{ n:i32=3; {declaration} }} export function main():void {{}}");
        assert!(check_program(&[SourceFile::entry("main.ts", &source)]).is_ok(), "{source}");
        let control = format!("@ValueType {source}");
        let errors = check_program(&[SourceFile::entry("main.ts", &control)]).unwrap_err();
        assert!(errors.iter().any(|e| e.message == "a lambda in a parameter default cannot capture `this`"
                || e.message == "async methods on `@ValueType` value classes are not in the decided surface"));
    }
}

#[test]
fn constructor_receiver_stores_require_all_fields() {
    // compiler.md §390 rule 2a. Cost: 12 checker calls; no native build.
    // tsc 5.9.2 accepts every source with the strict ES2022 flags.
    for store in [
        "this.cb = value; this.cb();",
        "const fs = [value]; fs[0]();",
        "g = value; callG();",
    ] {
        for alias in [false, true] {
            for initialized in [false, true] {
                let store = store.replace("value", if alias { "local" } else { "f" });
                let assignment = "this.o = new I();";
                let body = if initialized {
                    format!("{assignment} {store}")
                } else {
                    format!("{store} {assignment}")
                };
                let local = if alias { "const local = f;" } else { "" };
                let source = format!("let g:()=>i32=():i32=>0; function callG():i32 {{ return g(); }} class I {{ k:i32=1; }} class H {{ o:I; cb:()=>i32=():i32=>0; constructor(f:()=>i32=():i32=>this.o.k) {{ {local} {body} }} }} export function main():void {{ new H(); }}");
                let result = check_program(&[SourceFile::entry("main.ts", &source)]);
                if initialized {
                    assert!(result.is_ok(), "{source}: {result:?}");
                } else {
                    let errors = result.unwrap_err();
                    assert!(
                        errors.iter().any(|e| e
                            .message
                            .contains("uses `this` as a value before field `o` holds a value")),
                        "{source}: {errors:?}"
                    );
                }
            }
        }
    }
}
