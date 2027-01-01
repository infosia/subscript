// corpus: reject/r759-never-truth-member
// purpose: A never truth test preserves the diagnostic of the subsequent use.
// exercises: null, narrowing, callback, truth
// questions: compiler.md §454
// tsc: rejects TS2339
// expected-error: S011
class A { x: i32 = 1; }
function k(): boolean { return true; }
export function main(): void {
  let o: (A) | null = null;
  [new A()].forEach((v: A): void => { o = v; });
  if (o !== null) {
    if (o) { print(`${o.x}`); }
  }
}
