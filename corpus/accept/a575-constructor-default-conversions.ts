// corpus: accept/a575-constructor-default-conversions
// purpose: Check constructor default conversions beside function defaults.
// exercises: constructor, parameter-default, conversion
// questions: compiler.md §430
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
const KA: A = "y";
function ga(): A { return KA; }
function one(): i32 { print("one"); return 1; }
function gi(): i32 { return 1; }
class P1 { constructor(public s: string = KA) {} }
class P2 { constructor(public f: (q: i32) => i32 = one) {} }
function f0(v: string = KA): string { return `${v}`; }
class C0 { result: string; constructor(v: string = KA) { this.result = `${v}`; } }
class D0 { constructor(public v: string = KA) {} }
class G0<T> { result: string; constructor(public tag: T, v: string = KA) { this.result = `${v}`; } }
function f1(v: string = ga()): string { return `${v}`; }
class C1 { result: string; constructor(v: string = ga()) { this.result = `${v}`; } }
class D1 { constructor(public v: string = ga()) {} }
class G1<T> { result: string; constructor(public tag: T, v: string = ga()) { this.result = `${v}`; } }
function f2(a: A = KA, v: string = a): string { return `${v}`; }
class C2 { result: string; constructor(a: A = KA, v: string = a) { this.result = `${v}`; } }
class D2 { constructor(a: A = KA, public v: string = a) {} }
class G2<T> { result: string; constructor(public tag: T, a: A = KA, v: string = a) { this.result = `${v}`; } }
function f3(v: (q: i32) => i32 = gi): string { return `${v(0)}`; }
class C3 { result: string; constructor(v: (q: i32) => i32 = gi) { this.result = `${v(0)}`; } }
class D3 { constructor(public v: (q: i32) => i32 = gi) {} }
class G3<T> { result: string; constructor(public tag: T, v: (q: i32) => i32 = gi) { this.result = `${v(0)}`; } }
function f4(v: (q: i32) => i32 = (): i32 => 1): string { return `${v(0)}`; }
class C4 { result: string; constructor(v: (q: i32) => i32 = (): i32 => 1) { this.result = `${v(0)}`; } }
class D4 { constructor(public v: (q: i32) => i32 = (): i32 => 1) {} }
class G4<T> { result: string; constructor(public tag: T, v: (q: i32) => i32 = (): i32 => 1) { this.result = `${v(0)}`; } }
function f5(v: (q: i32) => i32 = () => 1): string { return `${v(0)}`; }
class C5 { result: string; constructor(v: (q: i32) => i32 = () => 1) { this.result = `${v(0)}`; } }
class D5 { constructor(public v: (q: i32) => i32 = () => 1) {} }
class G5<T> { result: string; constructor(public tag: T, v: (q: i32) => i32 = () => 1) { this.result = `${v(0)}`; } }
export function main(): void {
    print(new P1().s);
    print(`${new P2().f(0)}`);
    print(`${new C0().result} ${new D0().v} ${new G0<i32>(0).result} ${f0()}`);
    print(`${new C1().result} ${new D1().v} ${new G1<i32>(0).result} ${f1()}`);
    print(`${new C2().result} ${new D2().v} ${new G2<i32>(0).result} ${f2()}`);
    print(`${new C3().result} ${new D3().v(0)} ${new G3<i32>(0).result} ${f3()}`);
    print(`${new C4().result} ${new D4().v(0)} ${new G4<i32>(0).result} ${f4()}`);
    print(`${new C5().result} ${new D5().v(0)} ${new G5<i32>(0).result} ${f5()}`);
}
