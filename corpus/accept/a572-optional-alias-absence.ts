// corpus: accept/a572-optional-alias-absence
// purpose: Optional alias arguments preserve absence.
// exercises: optional-parameter, alias, nullish, method, constructor, generic
// questions: compiler.md §429 rules 1-3
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
type W = CEnum<{ x: 3; y: 9; }>;
function wire(a?: W): string { return a === undefined ? "U" : a; }
function fa(a?: A): string { if (a === undefined) { return "U"; } return a; }
function fw(a?: A): string { return fa(a); }
function fg(a?: A): string { a ??= "y"; return a; }
function fq(a?: A): string { return a ?? "y"; }
function fd(n: i32 = 3, a?: A): string { return `${fa(a)}${n}`; }
function two(a?: A, b?: A): string { return fa(a) + fa(b); }
function later(a?: A, b: string = fa(a)): string { return b; }
interface I { m(): string; }
class C implements I {
    value: string;
    constructor(a?: A) { this.value = fa(a); }
    m(a?: A): string { return fa(a); }
    static s(a?: A): string { return fa(a); }
}
function via<T extends I>(v: T): string { return v.m(); }
function generic<T>(v: T, a?: A): string { return fa(a); }
class Methods {
    m<U>(v: U, a?: A): string { return a === undefined ? "U" : a; }
    static s<U>(v: U, a?: A): string { return a === undefined ? "U" : a; }
}
function inferred<T>(v: T, a?: A): string { return a === undefined ? "U" : a; }
function inferredWire<T>(v: T, a?: W): string { return a === undefined ? "U" : a; }
function coalesce<T>(v: T, a?: A): string { return a ?? "y"; }
function assign<T>(v: T, a?: A): string { a ??= "y"; return a; }
function order<T>(xs: T[], a?: A, limit?: i32): string { return `${fa(a)}${limit ?? 0}`; }
function presenceDefault<T>(v: T, a?: A, b: string = a === undefined ? "U" : a): string { return b; }
class B<T> {
    value: string;
    constructor(v: T, a?: A) { this.value = a === undefined ? "U" : a; }
}
export function main(): void {
    print(fa()); print(fa(undefined)); print(fw()); print(fg()); print(fq());
    print(C.s()); print(new C().value); print(new C().m()); print(fd());
    print(fa("y")); print(fw("x")); print(generic<i32>(1));
    print(wire()); print(wire("y")); print(two("y")); print(two()); print(later()); print(via(new C()));
    print(inferred(1, undefined)); print(new Methods().m(1, undefined));
    print(Methods.s(1, undefined)); print(new B(1, undefined).value);
    print(order([1, 2], undefined, 5)); print(coalesce(1, undefined));
    print(assign(1, undefined)); print(inferredWire(1, undefined));
    print(presenceDefault(1, undefined));
}
