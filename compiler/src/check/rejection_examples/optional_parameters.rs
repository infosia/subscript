//! Site examples of the places that keep the rejection of an optional
//! parameter (compiler.md §406 rules 4, 5, and 8; §311).
use super::*;

/// One example of the variant `OptionalParameter`.
macro_rules! optional_example {
    ($ts:expr, $subscript:expr, $why:expr) => {{
        const ENTRY: DivergenceEntry = DivergenceEntry {
            ts: $ts,
            subscript: $subscript,
            why: $why,
            ..Divergence::OptionalParameter.entry()
        };
        Some(&ENTRY)
    }};
}

// §436: defaults require a declaration with a body.
macro_rules! surface_example {
    ($ts:expr, $subscript:expr, $why:expr) => {{
        const ENTRY: DivergenceEntry = DivergenceEntry {
            ts: $ts,
            subscript: $subscript,
            why: $why,
            ..Divergence::BodilessDeclareGenericMethod.entry()
        };
        Some(&ENTRY)
    }};
}

pub(super) fn example(site: RejectionSite) -> Option<&'static DivergenceEntry> {
    match site {
        RejectionSite::OptionalTypeParameter => optional_example!(
            "function f<T>(xs?: T): i32 { return 0; }",
            "function f<T>(xs: T | null = null): i32 { return 0; }",
            "A type argument can be a value type with another form of absence. Use a nullable parameter with a null default."
        ),
        RejectionSite::OptionalParameter => optional_example!(
            "function f(name?: string | null): i32 { return 0; }",
            "function f(name: string | null = null): i32 { return 0; }",
            "A nullable optional parameter has two absences. A nullable parameter with a null default has one."
        ),
        RejectionSite::OptionalLambdaParameter => optional_example!(
            "const g = (x?: i32): i32 => 0;",
            "function g(x?: i32): i32 { return x !== undefined ? x : 0; }",
            "A lambda has no presence parameter. A function declaration can declare an optional parameter of a non-nullable type."
        ),
        RejectionSite::DefaultInterfaceMethodParameter => surface_example!(
            "",
            "interface I { m(x: i32): i32; }",
            "An interface method has no body. Put the default on the class method."
        ),
        RejectionSite::DefaultConstructorSignatureParameter => surface_example!(
            "",
            "class C { v: i32; constructor(a: i32) { this.v = a; } }",
            "A constructor signature has no body. Put the default on the constructor body."
        ),
        RejectionSite::DefaultFunctionTypeParameter => surface_example!(
            "",
            "type F = (x: i32) => i32;",
            "A function type has no body. Put the default on the function body."
        ),
        RejectionSite::OptionalInterfaceMethodParameter => optional_example!(
            "interface I { m(x?: i32): i32; }",
            "interface I { m(x: i32): i32; }",
            "A call through an interface constraint passes each argument. A class method that implements the member can declare the parameter optional."
        ),
        RejectionSite::OptionalMirrorParameter => optional_example!(
            "// file: mirror.d.ts\n// @subscript-c-header include=\"x.h\"\ndeclare function take(x?: i32): void;\n// file: main.ts\nexport {};",
            "// file: mirror.d.ts\n// @subscript-c-header include=\"x.h\"\ndeclare function take(x: i32): void;\n// file: main.ts\nexport {};",
            "A mirror declaration crosses the C ABI, which has no omitted argument, so a call passes each argument."
        ),
        RejectionSite::OptionalParameterProperty => optional_example!(
            "class C { constructor(public x?: i32) {} }",
            "class C { x: i32 = 0; constructor(x?: i32) { if (x !== undefined) { this.x = x; } } }",
            "A field has no absent state. The constructor tests the optional parameter and assigns the field."
        ),
        RejectionSite::OptionalIndexAccessorParameter => optional_example!(
            "class C { [index: i32]: i32; get(index?: i32): i32 { return 0; } set(index: i32, value: i32): void {} }",
            "class C { [index: i32]: i32; get(index: i32): i32 { return 0; } set(index: i32, value: i32): void {} }",
            "An index read and an index write pass the index each time."
        ),
        RejectionSite::OptionalHostEntryParameter => optional_example!(
            "export function tick(x?: i32): void {}",
            "export function tick(x: i32): void {}",
            "The host calls the function through the C ABI, which has no omitted argument."
        ),
        RejectionSite::OptionalWorkerEntryParameter => optional_example!(
            "class M { v: i32 = 0; }\nfunction w(i: Inbox<M>, o: Outbox<M>, n?: i32): void {}\nfunction f(): void { Worker.spawn<M, M>(w); }",
            "class M { v: i32 = 0; }\nfunction w(i: Inbox<M>, o: Outbox<M>, n: i32 = 0): void {}\nfunction f(): void { Worker.spawn<M, M>(w); }",
            "A worker runs its entry through the C ABI, which has no omitted argument. A default value gives the argument."
        ),
        RejectionSite::OptionalParameterFunctionValue => optional_example!(
            "function f(x?: i32): i32 { return 0; }\nconst g = f;",
            "function f(x?: i32): i32 { return 0; }\nconst g = (x: i32): i32 => f(x);",
            "A function value has no presence parameter. A lambda that calls the function passes the argument."
        ),
        RejectionSite::OptionalParameterTestInLambda => optional_example!(
            "function f(x?: i32): boolean { const g = (): boolean => x === undefined; return g(); }",
            "function f(x?: i32): boolean { const absent = x === undefined; const g = (): boolean => absent; return g(); }",
            "The presence of an optional parameter is a fact of the body of its function. A lambda reads a value that the body gives it."
        ),
        RejectionSite::DefaultOptionalArgument => optional_example!(
            "function g(x: u64 = 5): u64 { return x; } function f(x?: u64): u64 { return g(x); }",
            "function g(x: u64 = 5): u64 { return x; } function f(x?: u64): u64 { return x !== undefined ? g(x) : g(); }",
            "A parameter with a default takes a value. Test presence first, then pass the value or omit the argument."
        ),
        RejectionSite::AbsentOptionalFallback => optional_example!(
            "function f(x?: u64, d?: u64): string { return `${x ?? d}`; }",
            "function f(x?: u64, d?: u64): string { if (d !== undefined) { return `${x ?? d}`; } return `absent`; }",
            "The fallback must have a value of its type. Test the fallback parameter first."
        ),
        RejectionSite::OptionalParameterRead => optional_example!(
            "function f(x?: i32): string { return `${x}`; }",
            "function f(x?: i32): string { return x !== undefined ? `${x}` : \"absent\"; }",
            "An absent parameter has no value of its type, so a read needs the presence test first."
        ),
        RejectionSite::OptionalParameterNullTest => optional_example!(
            "function f(x?: i32): boolean { return x === null; }",
            "function f(x?: i32): boolean { return x === undefined; }",
            "An optional parameter is absent or a value. Its absence has the spelling `undefined`."
        ),
        RejectionSite::OptionalParameterUndefinedStore => optional_example!(
            "function f(x?: i32): void { x = undefined; }",
            "no equivalent: An optional parameter of a value type becomes absent only when a call omits its argument.",
            "An optional parameter of a value type is absent only when a call omits its argument."
        ),
        _ => None,
    }
}
