// corpus: accept/a559-optional-parameter-of-a-reference-type
// purpose: compiler.md §415: optional reference parameters carry presence.
// exercises: optional-parameter, reference, async, generator, collection
// questions: compiler.md §415 rules 1-5
// tsc: accepts; js-comparable: yes
class A { x: i32 = 7; }
function f(a?: A): i32 { if (a !== undefined) { return a.x; } return 0; }
function s(v?: string): string { return v ?? "none"; }
function n(xs?: i32[]): i32 { if (xs === undefined) { return -1; } return xs.length; }
function c(cb?: (v: i32) => i32): i32 { return cb !== undefined ? cb(1) : 0; }
function m(k?: Map<string, i32>): i32 { return k !== undefined ? k.size : 0; }
function pass(a?: A): i32 { return f(a); }
function store(a?: A): i32 { a ??= new A(); return a.x; }
function assign(a?: A): i32 { a = new A(); return a.x; }
function capture(a?: A): i32 {
  if (a !== undefined) { const read = (): i32 => a.x; return read(); }
  return 0;
}
class Calls {
  value: i32;
  constructor(a?: A) { this.value = f(a); }
  method(a?: A): i32 { return f(a); }
  static method(a?: A): i32 { return f(a); }
}
async function tick(): Promise<i32> { return 1; }
async function after(a?: A): Promise<i32> {
  await tick();
  return a !== undefined ? a.x : 0;
}
function* generate(a?: A): Generator<i32> {
  yield 1;
  yield a !== undefined ? a.x : 0;
}
function allocate(a?: A): i32 {
  const xs: i32[] = [1, 2];
  return f(a) + xs.length;
}
export async function main(): Promise<void> {
  const a = new A();
  const map = new Map<string, i32>();
  map.set("a", 1);
  print(`${f()} ${f(a)} ${s()} ${s("x")} ${n()} ${n([1, 2])} ${c()} ${c((v: i32): i32 => v + 1)} ${m()} ${m(map)}`);
  print(`${pass()} ${pass(undefined)} ${pass(a)} ${store()} ${store(a)} ${assign()} ${capture()} ${capture(a)}`);
  const absent = new Calls();
  const present = new Calls(a);
  print(`${absent.value} ${present.value} ${absent.method()} ${present.method(a)} ${Calls.method()} ${Calls.method(a)}`);
  print(`${await after()} ${await after(a)}`);
  for (const value of generate()) { print(`${value}`); }
  for (const value of generate(a)) { print(`${value}`); }
  let total: i32 = 0;
  for (let i: i32 = 0; i < 2000; i += 1) { total += allocate(); }
  print(`${total}`);
}
