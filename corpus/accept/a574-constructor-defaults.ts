// corpus: accept/a574-constructor-defaults
// purpose: Check legal constructor defaults beside function defaults; the pin passes this control, so it is not Red.
// exercises: constructor, parameter-default, conversion
// questions: compiler.md §430
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
class B { n: i32 = 6; }
enum E { One = 8 }
class C0 { constructor(public v: A = "x") {} }
function f0(v: A = "x"): string { return `${v}`; }
class C1 { constructor(public v: B | null = null) {} }
function f1(v: B | null = null): string { return `${v === null}`; }
class C2 { constructor(public v: f64 = 3) {} }
function f2(v: f64 = 3): string { return `${v}`; }
class C3 { constructor(public v: i64 = 4) {} }
function f3(v: i64 = 4): string { return `${v}`; }
class C4 { constructor(public v: i32[] = [5, 6]) {} }
function f4(v: i32[] = [5, 6]): string { return `${v[0]}`; }
class C5 { constructor(public v: B = new B()) {} }
function f5(v: B = new B()): string { return `${v.n}`; }
class C6 { constructor(public v: () => i32 = (): i32 => 7) {} }
function f6(v: () => i32 = (): i32 => 7): string { return `${v()}`; }
class C7 { constructor(public v: E = E.One) {} }
function f7(v: E = E.One): string { return `${v}`; }
class Earlier { constructor(public n: i32 = 9, public v: i32 = n) {} }
function earlier(n: i32 = 9, v: i32 = n): string { return `${v}`; }
export function main(): void {
    { const v = new C0().v; print(`${v} ${f0()}`); }
    { const v = new C1().v; print(`${v === null} ${f1()}`); }
    { const v = new C2().v; print(`${v} ${f2()}`); }
    { const v = new C3().v; print(`${v} ${f3()}`); }
    { const v = new C4().v; print(`${v[0]} ${f4()}`); }
    { const v = new C5().v; print(`${v.n} ${f5()}`); }
    { const v = new C6().v; print(`${v()} ${f6()}`); }
    { const v = new C7().v; print(`${v} ${f7()}`); }
    print(`${new Earlier().v} ${earlier()}`);
}
