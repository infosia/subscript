// corpus: accept/a633-nullable-truth-test
// purpose: A nullable value with no false value uses its null test.
// exercises: condition, logical, narrowing
// questions: compiler.md §447
// tsc: accepts; js-comparable: yes
class A { x: i32 = 3; run(): void { print("run"); } }
class Box<T> { value: T; constructor(value: T) { this.value = value; } }
@ValueType class V { x: i32 = 2; }
class H { a: A | null = null; }
function f(a: A | null): i32 {
 if (!a || a.x < 1) { return 0; }
 if (a.x > 1) { return a.x; } return 1;
}
function places(a: A | null): void {
 print(`${a ? a.x : 0} ${!!a}`);
 if (a && a.x > 1) { print(`${a.x}`); }
 while (a) { print(`${a.x}`); break; }
 do { print("do"); } while (a && a.x < 0);
 for (; a;) { print(`${a.x}`); break; }
 a && a.run(); a || print("absent");
}
function optional(a?: A): i32 { if (a) { return a.x; } return 0; }
function field(h: H): i32 { if (h.a) { return h.a.x; } return 0; }
function cb(): i32 { return 7; }
function types(v: V | null, b: Box<i32> | null, xs: i32[] | null,
 m: Map<string, A> | null, s: Set<i32> | null, c: (() => i32) | null, e: Error | null): void {
 if (v) { print(`${v.x}`); } if (b) { print(`${b.value}`); }
 if (xs) { print(`${xs.length}`); } if (m) { print(`${m.size}`); }
 if (s) { print(`${s.size}`); } if (c) { print(`${c()}`); }
 if (e) { print(e.message); }
}
class Pool<T> {
 free: T[] = [];
 get(make: () => T): T { const p = this.free.pop(); if (p) { return p; } return make(); }
}
function lazy(h: H): i32 {
 if (!h.a) { h.a = new A(); }
 if (h.a) { return h.a.x; }
 return 0;
}
export function main(): void {
 print(`${new Pool<A>().get((): A => new A()).x} ${lazy(new H())}`);
 print(`${f(new A())} ${f(null)} ${optional(new A())} ${optional()} ${field(new H())}`);
 places(new A()); places(null);
 types(new V(), new Box<i32>(4), [1], new Map<string, A>(), new Set<i32>(), cb, new Error("e"));
 types(null, null, null, null, null, null, null);
 const m = new Map<string, A>(); m.set("a", new A());
 const a = m.get("a"); if (a) { print(`${a.x}`); }
 const found = [new A()].find((x: A): boolean => x.x === 3);
 if (found) { print(`${found.x}`); }
}
