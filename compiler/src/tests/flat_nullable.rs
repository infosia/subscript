use super::check_one;

// §457.2: checker-only programs, each expected below 0.5 s.
#[test]
fn flat_nullable_binding_sources_and_positions() {
    let pre = "class A { x: i32 = 1; } function gn(): A | null { return new A(); }";
    let rows = [
        "function f<T>(x:T):((T)) | null{return x;} const b=f<A | null>(gn());",
        "function f<T>(x:T | null):T | null{return x;} const b = f<A | null>(gn());",
        "function f<T>(x:T[]):T | null{return x[0];} const xs:(A | null)[]=[gn()]; const b:A | null=f(xs);",
        "function f<T>(x:T | null):T{if(x===null) throw new Error(\"n\");return x;} const b:A | null=f(gn());",
        "class B<T>{f:T | null=null; constructor(public p:T | null){} get():T | null{return this.p;}} const b=new B<A | null>(gn());",
        "class B{f<U>(x:U | null):U | null{return x;}} const b=new B().f<A | null>(gn());",
        "function f<T>(x:T):T | null{const y:T | null=x; return y;} const b=f<A | null>(gn());",
        "function f<T>(x:T):T | null{const ys:(T | null)[]=[x]; return ys[0];} const b=f<A | null>(gn());",
        "function f<T>(x:T):T | null{const m=new Map<string,T | null>();m.set(\"a\",x);return x;} const b=f<A | null>(gn());",
        "function f<T>(x:T):T | null{const g=(y:T | null):T | null=>y;return g(x);} const b=f<A | null>(gn());",
        "function id<T>(x:T):T{return x;} function f<T>(x:T | null):T | null{return x;} const b:A | null=f(id(gn()));",
        "class B<T>{constructor(public x:T | null){} read():T | null{if(this.x!==null)return this.x;return null;}} const b=new B<A | null>(gn()).read();",
    ];
    for row in rows {
        let (declarations, body) = row.rsplit_once(" const b").expect("test has a call");
        let src = format!("{pre} {declarations} export function main():void{{const b{body}}}");
        assert!(check_one(&src).is_ok(), "{row}: {:?}", check_one(&src));
    }
}

#[test]
fn flat_nullable_keeps_absence_controls() {
    let pre = "class H{f:A | undefined=undefined;} function take(a:A | undefined):void{} function id<T>(a:T):T{return a;} class A { x:i32=1; } function gn():A | null{return new A();} function gu():A | undefined{return new A();} function n<T>(a:T | null):T{if(a===null)throw new Error(\"n\");return a;} function u<T>(a:T | undefined):T{if(a===undefined)throw new Error(\"n\");return a;}";
    for (body, code) in [
        ("const b:A | null=n(gn());", None),
        ("const b:A | undefined=u(gu());", None),
        ("take(u(gu()));", None),
        ("const h=new H(); h.f=u(gu());", None),
        ("let b:A | undefined=undefined; b=u(gu());", None),
        ("const b:A | null=id(gn());", None),
        ("const b:A=n<A | null>(gn());", Some("S005")),
        ("const b:A | null=u(gu());", Some("S011")),
        ("const b:A | undefined=n(gn());", Some("S011")),
        ("const b:A | undefined=id(gu());", Some("S012")),
    ] {
        let result = check_one(&format!("{pre} export function main():void{{{body}}}"));
        if let Some(code) = code {
            let errors = result.expect_err(body);
            assert!(
                errors.iter().any(|d| d.code.as_str() == code),
                "{body}: {errors:?}"
            );
        } else {
            assert!(result.is_ok(), "{body}: {result:?}");
        }
    }
}

#[test]
fn flat_nullable_instance_result_substitution() {
    use crate::types::{Absence, ClassId, ConstrainedInstance, Type};

    for absence in [Absence::Null, Absence::Undefined] {
        let base = Type::Class(ClassId(0));
        let parameter = Type::ConstrainedInstance(Box::new(ConstrainedInstance {
            name: "T".into(),
            identity: 1,
            constraint: None,
            instance: base.clone(),
        }));
        let result = Type::nullable_spelled(parameter, absence);
        let argument = Type::nullable_spelled(base, absence);
        assert_eq!(
            result.substitute_instances(&[(1, argument.clone())]),
            argument
        );
    }
}
