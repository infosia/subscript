//! §458: bounded checker programs with independent positive and negative controls.
use super::check_one;

// Checker only: 0.114 s for 42 checks.
#[test]
fn undefined_nested_positions() {
    let pre = "class A { n:i32=1; } function g():A|undefined{return undefined;} function id<T>(x:T):T{return x;} class B<T>{constructor(public x:T){}}";
    for row in [
        "const x=id(g());", "const x=id<A|undefined>(g());",
        "const x=new B(g());", "const x=new B<A|undefined>(g());",
        "const x=[g()];", "const x:(A|undefined)[]=[g()];",
        "const x=()=>g();", "const x=():A|undefined=>g();",
        "const x=(a:A|undefined):boolean=>a===undefined;",
        "const x=[1].map((n:i32)=>g());", "const x=g;",
        "type F=(a:A|undefined)=>A|undefined; const x:F=(a:A|undefined):A|undefined=>a;",
        "type M=A|undefined; const x:M=g();",
        "const x=new Map<string,A|undefined>(); x.set(\"a\",undefined);",
        "const x:(A|undefined)[][]=[[g()]]; JSON.stringify(x);",
        "const x:(A|undefined)[]=[undefined]; x.push(undefined); x.unshift(undefined); x.fill(undefined); x.includes(undefined); x.indexOf(undefined); x.lastIndexOf(undefined);",
        "const x:FixedArray<A|undefined,1>=[undefined];",
        "const x=Array.of<A|undefined>(undefined);",
        "const x=new Map<string,A|undefined>(); x.getOr(\"a\",undefined);",
        "async function f():Promise<void>{const a=await Promise.resolve<A|undefined>(undefined);}",
        "const x:A[]=[]; const a=x.reduce((acc:A|undefined,v:A):A|undefined=>acc,undefined);",
    ] {
        let src=format!("{pre} {row} export function main():void{{}}");
        assert!(check_one(&src).is_ok(), "{row}: {:?}",check_one(&src));
        let changed = if row.contains("A|undefined") {
            row.replace("A|undefined", "A|null|undefined")
        } else if row.contains("id(g())") {
            row.replace("id(g())", "id<A|null|undefined>(g())")
        } else if row.contains("new B(g())") {
            row.replace("new B(g())", "new B<A|null|undefined>(g())")
        } else if row.contains("g()") {
            row.replace("g()", "id<A|null|undefined>(g())")
        } else {
            row.replace("const x=g", "const x:(a:A|null|undefined)=>void=g")
        };
        let control = format!("{pre} {changed} export function main():void{{}}");
        let errors = check_one(&control).expect_err("mixed spelling control");
        assert!(errors.iter().any(|e| e.code.as_str() == "S011"), "{control}: {errors:?}");
    }
}

#[test]
fn undefined_operation_controls() {
    assert!(check_one(
        "class A {} @Descriptor class D { x!: A | undefined; } export function main():void{}"
    )
    .is_ok());
    let pre="class A{n:i32=1;} function g():A|undefined{return undefined;} class B<T>{constructor(public x:T){}}";
    for (bad, good) in [
        ("JSON.stringify(g());", "JSON.stringify([g()]);"),
        (
            "function show<T>(a:T):string{return JSON.stringify(a);} show(g());",
            "function show<T>(a:T):string{return JSON.stringify(a);} show([g()]);",
        ),
        (
            "const a=g();JSON.stringify(a);",
            "const a=g();if(a!==undefined)JSON.stringify(a);",
        ),
        (
            "JSON.parse<A|undefined>(\"null\");",
            "JSON.parse<(A|null)[]>(\"[]\");",
        ),
        (
            "const x=[g()];x.sort((a:A|undefined,b:A|undefined):i32=>0);",
            "const x:A[]=[];x.sort((a:A,b:A):i32=>0);",
        ),
        (
            "function f<T>(a:T,b:T=a):void{} f<A|undefined>(g());",
            "function f<T>(a:T,b:T=a):void{} f<A|null>(null);",
        ),
        (
            "JSON.stringify(new B<A|undefined>(g()));",
            "JSON.stringify(new B<A|null>(null));",
        ),
        (
            "const x:A|null|undefined=undefined;",
            "const x:A|undefined=undefined;",
        ),
        (
            "type S=\"a\"|\"b\"; const x:S|undefined=undefined;",
            "type S=\"a\"|\"b\"; const x:S|null=null;",
        ),
        (
            "function f(a?:A|undefined):void{}",
            "function f(a?:A):void{}",
        ),
        (
            "@Descriptor class D{x!:(A|undefined)[];}",
            "@Descriptor class D{x!:(A|null)[];}",
        ),
        (
            "@Descriptor class D{x!:B<A|undefined>;}",
            "@Descriptor class D{x!:B<A|null>;}",
        ),
        (
            "const m=new Map<A|undefined,string>();",
            "const m=new Map<A,string>();",
        ),
        ("const s=new Set<A|undefined>();", "const s=new Set<A>();"),
        (
            "const m=new Map<string,A|undefined>();m.get(\"a\");",
            "const m=new Map<string,A>();m.get(\"a\");",
        ),
        (
            "const x:(A|undefined)[]=[];x.find((a:A|undefined):boolean=>true);",
            "const x:A[]=[];x.find((a:A):boolean=>true);",
        ),
        (
            "const x=[undefined];",
            "const x:(A|undefined)[]=[undefined];",
        ),
    ] {
        let bad = format!("{pre} {bad} export function main():void{{}}");
        let good = format!("{pre} {good} export function main():void{{}}");
        let code = if bad.contains("sort(")
            || bad.contains("new Set")
            || bad.contains("new Map<A|")
            || bad.contains(".get(")
            || bad.contains(".find(")
            || bad.contains("JSON.stringify(new B")
        {
            "S014"
        } else if bad.contains("A|null|undefined") || bad.contains("type S=") {
            "S011"
        } else {
            "S012"
        };
        let errors = check_one(&bad).expect_err("operation control");
        assert!(
            errors.iter().any(|e| e.code.as_str() == code),
            "{bad}: {errors:?}"
        );
        assert!(check_one(&good).is_ok(), "{good}: {:?}", check_one(&good));
    }
}

// §458.1 rules 4 and 5: null twins have a JSON form and call the comparator.
#[test]
fn undefined_operation_null_twins() {
    for body in [
        "JSON.stringify(g());",
        "const a=g(); JSON.stringify(a);",
        "const h=new H(g()); JSON.stringify(h.a);",
        "const h:H|undefined=new H(g()); JSON.stringify(h?.a);",
        "JSON.parse<A|undefined>(\"null\");",
        "const xs:(A|undefined)[]=[g()];xs.sort((a:A|undefined,b:A|undefined):i32=>0);",
    ] {
        let source=format!("class A{{n:i32=1;}} class H{{constructor(public a:A|undefined){{}}}} function g():A|undefined{{return undefined;}} export function main():void{{{body}}}");
        let errors = check_one(&source).expect_err("undefined operation");
        let code = if body.contains("sort") {
            "S014"
        } else {
            "S012"
        };
        assert!(errors.iter().any(|e| e.code.as_str() == code), "{errors:?}");
        // Optional chains keep an undefined result even for a null receiver.
        let control = if body.contains("h?.a") {
            source.replace(
                "JSON.stringify(h?.a)",
                "if(h!==undefined)JSON.stringify(new A())",
            )
        } else {
            source.replace("undefined", "null")
        };
        assert!(
            check_one(&control).is_ok(),
            "{control}: {:?}",
            check_one(&control)
        );
    }
}

// §458.1 rule 5: the correction removes the undefined spelling before sort.
#[test]
fn undefined_sort_correction() {
    let source = "class A{n:i32=1;} export function main():void{const xs:(A|undefined)[]=[undefined,new A()];const present:A[]=[];for(const a of xs){if(a!==undefined)present.push(a);}present.sort((a:A,b:A):i32=>a.n-b.n);}";
    assert!(check_one(source).is_ok());
    let control = source.replace("undefined", "null");
    assert!(check_one(&control).is_ok());
}

// Checker only: 0.052 s for the bounded operation controls.
#[test]
fn undefined_parse_and_default_operations() {
    let pre = "class A { n:i32=1; } function g():A|undefined{return undefined;}";
    for bad in [
        "JSON.parse<(A|undefined)[]>(\"[null]\");",
        "const xs:(A|undefined)[]=JSON.parse(\"[null]\");",
        "class H{xs:(A|undefined)[]=[];} JSON.parse<H>(\"{\\\"xs\\\":[null]}\");",
        "function p<T>(t:string):T{return JSON.parse(t);} p<(A|undefined)[]>(\"[null]\");",
        "function f(a=g()):void{} f(g());",
        "class H{f(a=g()):void{}}new H().f(g());",
        "class H{static f(a=g()):void{}}H.f(g());",
        "class H{constructor(a=g()){}}new H(g());",
        "class H{constructor(public a:A|undefined=g()){}}new H(g());",
        "const xs:(A|undefined)[]=[g()];function f(a=xs[0]):void{}f(g());",
        "class H{a:A|undefined=g();}const h=new H();function f(a=h.a):void{}f(g());",
        "const xs:(A|undefined)[]=[g()];function f(a=xs.pop()):void{}f(g());",
        "function f(a=true?g():g()):void{}f(g());",
        "const f=(a=g()):void=>{};f(g());",
        "function f<T>(a:T,b=a):T{return b;}f(g(),g());",
    ] {
        let source = format!("{pre} {bad} export function main():void{{}}");
        let errors = check_one(&source).expect_err("undefined operation");
        assert!(
            errors.iter().any(|e| e.code.as_str() == "S012"),
            "{source}: {errors:?}"
        );
        assert!(
            check_one(&source.replace("undefined", "null")).is_ok(),
            "{source}"
        );
    }
    let map = format!(
        "{pre} JSON.parse<Map<string,A|undefined>>(\"{{}}\");export function main():void{{}}"
    );
    let errors = check_one(&map).expect_err("nested spelling precedes domain");
    assert!(errors.iter().any(|e| e.code.as_str() == "S012"));
    let errors = check_one(&map.replace("undefined", "null")).expect_err("Map JSON domain");
    assert!(errors.iter().any(|e| e.code.as_str() == "S014"));
    for good in [
        "const xs:(A|undefined)[][]=[[g()]];xs.sort((a,b)=>a.length-b.length);",
        "const xs:(A|undefined)[]=[];const ys:(A|undefined)[]=[...xs,undefined];",
        "function f(xs:(A|undefined)[]):void{}const ys:(A|undefined)[]=[];f([undefined,...ys]);",
        "class H{get x():A|undefined{return g();}set x(v:A|undefined){}}const h=new H();h.x=undefined;",
        "class H{static get x():A|undefined{return g();}static set x(v:A|undefined){}}H.x=undefined;",
        "function* f():Generator<A|undefined>{yield undefined;}",
    ] {
        let source=format!("{pre} {good} export function main():void{{}}");
        assert!(check_one(&source).is_ok(),"{source}: {:?}",check_one(&source));
        assert!(check_one(&source.replace("undefined","null")).is_ok(),"{source}");
    }
}

// §458.1 rule 4a: every resolved target source rejects the spelling.
#[test]
fn undefined_parse_resolved_targets() {
    for ty in ["A|undefined", "(A|undefined)[]", "((A|undefined)[])[]"] {
        for body in [
            format!("JSON.parse<{ty}>(s);"),
            format!("const a:{ty}=JSON.parse(s);"),
            format!("let a:{ty}=JSON.parse(s);a=JSON.parse(s);"),
            format!("function f(a:{ty}):void{{}}f(JSON.parse(s));"),
            format!("const xs:({ty})[]=[];xs.push(JSON.parse(s));"),
            format!("const xs:({ty})[]=[JSON.parse(s)];"),
            format!("const m=new Map<string,{ty}>();m.set(\"a\",JSON.parse(s));"),
            format!("const f=():{ty}=>JSON.parse(s);"),
            format!("function f():{ty}{{return JSON.parse(s);}}f();"),
            format!("function f<T>(s:string):T{{return JSON.parse(s);}}f<{ty}>(s);"),
            format!("function f<T>(s:string,a:T):T{{return JSON.parse(s);}}const a:{ty}=undefined;f(s,a);"),
            format!("function f<T>(s:string):T{{return JSON.parse(s);}}function h<T>(s:string):T{{return f<T>(s);}}h<{ty}>(s);"),
            format!("class H<T>{{a:T;constructor(s:string){{this.a=JSON.parse(s);}}}}new H<{ty}>(s);"),
            format!("type U={ty};JSON.parse<U>(s);"),
        ] {
            let source=format!("class A{{n:i32=1;}}const s=\"null\"; {body} export function main():void{{}}");
            let errors=check_one(&source).expect_err("undefined parse target");
            assert!(errors.iter().any(|e|e.code.as_str()=="S012"),"{source}: {errors:?}");
        }
    }
}

// §458.1: the diagnostic correction compiles for each absence spelling.
#[test]
fn undefined_indexed_corrections_check() {
    for absence in ["undefined", "null"] {
        for (ty, init, bad, good) in [
            ("A", "new A()", "print(`${xs[0].x}`);", "print(`${v.x}`);"),
            ("A", "new A()", "const a:A=xs[0];", "const a:A=v;"),
            ("A", "new A()", "take(xs[0]);", "take(v);"),
            ("(()=>void)", "()=>{}", "xs[0]();", "v();"),
            ("((n:i32)=>i32)", "(n:i32):i32=>n", "xs[0](1);", "v(1);"),
        ] {
            let prefix=format!("class A{{x:i32=1;}}function take(a:A):void{{}}export function main():void{{const xs:({ty}|{absence})[]=[{init}];");
            let errors = check_one(&format!("{prefix}{bad}}}")).expect_err("indexed nullable use");
            assert!(
                errors
                    .iter()
                    .any(|e| e.message.contains(&format!("may be {absence} here"))),
                "{errors:?}"
            );
            let correction = format!("{prefix}const v=xs[0];if(v!=={absence}){{{good}}}}}");
            assert!(
                check_one(&correction).is_ok(),
                "{correction}: {:?}",
                check_one(&correction)
            );
        }
    }
}

// §458: Map receiver corrections use the value's absence spelling.
#[test]
fn undefined_map_corrections_check() {
    for absence in ["undefined", "null"] {
        let prefix=format!("class A{{n:i32=1;}}function g():Map<string,A>|{absence}{{return {absence};}}export function main():void{{const m=g();");
        let errors = check_one(&format!("{prefix}const copy=new Map(m);}}"))
            .expect_err("nullable Map source");
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains(&format!("may be {absence} here"))),
            "{errors:?}"
        );
        let correction = format!("{prefix}if(m!=={absence}){{const copy=new Map(m);}}}}");
        assert!(
            check_one(&correction).is_ok(),
            "{correction}: {:?}",
            check_one(&correction)
        );
        let prefix=format!("class A{{n:i32=1;}}export function main():void{{const m=new Map<string,A|{absence}>();const a=m.getOr(\"a\",{absence});");
        assert!(check_one(&format!("{prefix}print(`${{a.n}}`);}}")).is_err());
        let correction = format!("{prefix}if(a!=={absence}){{print(`${{a.n}}`);}}}}");
        assert!(
            check_one(&correction).is_ok(),
            "{correction}: {:?}",
            check_one(&correction)
        );
    }
}
