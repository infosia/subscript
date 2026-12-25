// corpus: accept/a560-optional-reference-parameter-is-an-undefined-value
// purpose: compiler.md §416: optional reference parameters are undefined values.
// exercises: optional-parameter, reference, async, generator, nullish
// questions: compiler.md §416 rules 1-9
// tsc: accepts; js-comparable: yes
class A { x: i32 = 7; }
function f(a?: A): i32 { return a?.x ?? 0; }
function h(a?: A): i32 { return a != null ? a.x : 0; }
function pass(a?: A): i32 { return f(a); }
function relay(a?: A): i32 { return pass(a); }
function gen<T>(xs?: T[]): i32 { return xs !== undefined ? xs.length : -1; }
function result(a?: A): A | undefined { if (a === undefined) { return undefined; } return a; }
function assign(a?: A): i32 { a ??= new A(); return a.x; }
function capture(a?: A): i32 { const r = (): i32 => a !== undefined ? a.x : 0; return r(); }
function cb(c?: (v: i32) => i32): i32 { return c !== undefined ? c(1) : 0; }
interface I { m(): i32; }
class C implements I {
    x: i32;
    constructor(a?: A) { this.x = a?.x ?? 0; }
    m(a?: A): i32 { return a?.x ?? 0; }
    static s(a?: A): i32 { return a != null ? a.x : 0; }
}
function call<T extends I>(v: T): i32 { return v.m(); }
async function later(a?: A): Promise<i32> { await Promise.resolve(1); return a?.x ?? 0; }
function* values(a?: A): Generator<i32> { yield 1; yield a?.x ?? 0; }
interface RequiredI { m(a: A): i32; }
class RequiredC implements RequiredI { m(a?: A): i32 { return a !== undefined ? a.x : -1; } }
function requiredCall<T extends RequiredI>(v: T): i32 { return v.m(new A()); }
function inferred(ys?: i32[]): i32 { return gen(ys); }
export async function main(): Promise<void> {
    const o = new RequiredC();
    print(`${requiredCall(o)} ${o.m()} ${inferred()} ${inferred([1, 2])}`);
    const a = new A();
    const m = new Map<string, A>();
    m.set("a", a);
    const xs: A[] = [a];
    print(`${f()} ${f(undefined)} ${f(a)} ${f(m.get("a"))} ${f(m.get("b"))}`);
    print(`${f(xs.find((v: A): boolean => v.x === 7))} ${f(result())} ${f(result(a))}`);
    print(`${h()} ${h(a)} ${relay()} ${relay(a)} ${gen<i32>()} ${gen<i32>([1, 2])}`);
    print(`${assign()} ${capture()} ${capture(a)} ${cb()} ${cb((v: i32): i32 => v + 6)}`);
    const c = new C(a);
    print(`${new C().x} ${c.x} ${c.m()} ${c.m(a)} ${C.s()} ${C.s(a)} ${call(c)}`);
    print(`${await later()} ${await later(a)}`);
    for (const v of values()) { print(`${v}`); }
    for (const v of values(a)) { print(`${v}`); }
}
