// corpus: accept/a646-undefined-below-the-top-level
// purpose: The undefined spelling follows the null spelling below the top level.
// exercises: undefined, inference, containers, function values, JSON
// questions: compiler.md §458
// js-comparable: yes
// tsc: accepts
class A { constructor(public n: i32) {} }
@ValueType class V { constructor(public n: i32) {} }
class Box<T> { constructor(public value: T) {} }
type Maybe = A | undefined;
type F = (a: A | undefined) => A | undefined;
function gx(n: i32): A | undefined { if (n === 0) { return undefined; } return new A(n); }
function id<T>(x: T): T { return x; }
function absent(a: A | undefined): boolean { return a === undefined; }
function value(a: A | undefined): i32 { if (a === undefined) { return -1; } return a.n; }
export function main(): void {
  for (let n: i32 = 0; n < 2; n++) {
    const a = id(gx(n));
    print(`${value(a)}`);
    const b = id<A | undefined>(gx(n));
    print(`${value(b)}`);
    const box = new Box(gx(n));
    const explicit = new Box<A | undefined>(gx(n));
    print(`${value(box.value)} ${value(explicit.value)}`);
    const xs = [gx(n)];
    const ys: (A | undefined)[] = [gx(n)];
    print(`${value(xs[0])} ${value(ys[0])}`);
    const f = () => gx(n);
    const h = (): A | undefined => gx(n);
    const fn: F = (a: A | undefined): A | undefined => a;
    const pick = gx;
    const test = absent;
    print(`${value(f())} ${value(h())} ${value(fn(pick(n)))} ${test(gx(n))}`);
    const mapped = [n].map((k: i32) => gx(k));
    print(`${value(mapped[0])}`);
    const nested: (A | undefined)[][] = [[gx(n)]];
    nested.sort((a, b) => a.length - b.length);
    print(JSON.stringify(nested));
    const alias: Maybe = gx(n);
    print(`${value(alias)}`);
    const m = new Map<string, A | undefined>();
    m.set("a", gx(n));
    print(`${value(m.getOr("a", undefined))}`);
    const v: V | undefined = n === 0 ? undefined : new V(n);
    const vs: (V | undefined)[] = [v];
    print(JSON.stringify(vs));
  }
  const predicate = (a: A | undefined): boolean => a === undefined;
  print(`${predicate(gx(0))} ${predicate(gx(1))}`);
  const spread: (A | undefined)[] = [undefined, ...[gx(1)], undefined];
  print(JSON.stringify(spread));
  print(show([undefined, ...spread]));
  const h = new Holder();
  h.x = undefined; Holder.y = undefined;
  print(`${value(h.x)} ${value(Holder.y)}`);
  for (const a of values()) { print(`${value(a)}`); }
  const tokens: (A | undefined)[] = [undefined];
  tokens.push(undefined);
  tokens.unshift(undefined);
  tokens.fill(undefined);
  print(`${tokens.includes(undefined)} ${tokens.indexOf(undefined)} ${tokens.lastIndexOf(undefined)}`);
  print(JSON.stringify(tokens));
  const arrow = (): A | undefined => undefined;
  print(`${arrow() === undefined}`);
}

class Holder {
  a: A | undefined = gx(1);
  static b: A | undefined = gx(1);
  get x(): A | undefined { return this.a; }
  set x(v: A | undefined) { this.a = v; }
  static get y(): A | undefined { return Holder.b; }
  static set y(v: A | undefined) { Holder.b = v; }
}
function* values(): Generator<A | undefined> { yield undefined; yield gx(1); }

function show(xs: (A | undefined)[]): string { return JSON.stringify(xs); }
