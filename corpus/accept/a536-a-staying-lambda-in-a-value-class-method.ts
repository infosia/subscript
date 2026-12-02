// corpus: accept/a536-a-staying-lambda-in-a-value-class-method
// purpose: A staying callback uses the receiver address of a value class method.
// exercises: lambda, capture, value-class, nested-field, fixed-array, getter, array-callback, map
// questions: compiler.md §385 rules 1 to 8, collisions.md C2
// tsc: accepts
// js-comparable: no C2: The ValueType decorator needs a shim. An assignment and a FixedArray index copy a value.
@ValueType
class Inner { n: i32 = 0; }
@ValueType
class V {
  n: i32 = 0;
  inner: Inner = new Inner();
  add(xs: i32[]): void { xs.forEach((x: i32): void => { this.n += x; }); }
  sum(xs: i32[]): i32 { return xs.reduce((a: i32, x: i32): i32 => a + x + this.n, 0); }
  bump(): void { this.n += 10; }
  bumps(): void { [1, 2].forEach((x: i32): void => { this.bump(); }); }
  read(): i32 { return ((): i32 => this.n + 1)(); }
  nested(): void { [1, 2].forEach((x: i32): void => { [3].forEach((y: i32): void => { this.n += x + y; this.inner.n += y; }); }); }
  mapped(): i32 { return [1, 2].map((x: i32): i32 => this.n + x).reduce((a: i32, x: i32): i32 => a + x, 0); }
  sorted(): string { const xs: i32[] = [3, 1, 2]; xs.sort((a: i32, b: i32): i32 => (a - b) * this.n); return xs.join(","); }
  mapEach(): void { const m = new Map<i32, i32>(); m.set(1, 4); m.set(2, 5); m.forEach((v: i32, k: i32): void => { this.n += v; }); }
  get next(): i32 { return ((): i32 => this.n + 1)(); }
}
class Holder { v: V = new V(); }
export function main(): void {
  const v = new V();
  v.add([1, 2, 3]); print(`${v.n}`);
  print(`${v.sum([1, 2])} ${v.n}`);
  v.bumps(); print(`${v.n}`);
  print(`${v.read()} ${v.n}`);
  v.nested(); print(`${v.n} ${v.inner.n}`);
  print(`${v.mapped()} ${v.sorted()}`);
  v.mapEach(); print(`${v.n} ${v.next}`);
  const h = new Holder(); h.v.add([2, 3]); print(`${h.v.n}`);
  const a: FixedArray<V, 1> = [new V()]; a[0].add([4, 5]); print(`${a[0].n}`);
  const copy: V = v; copy.add([1]); print(`${copy.n} ${v.n}`);
}
