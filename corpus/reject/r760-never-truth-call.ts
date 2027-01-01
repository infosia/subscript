// corpus: reject/r760-never-truth-call
// purpose: A never truth test preserves the diagnostic of the subsequent use.
// exercises: null, narrowing, callback, truth
// questions: compiler.md §454
// tsc: rejects TS2349
// expected-error: S011
class A { x: i32 = 1; }
function k(): boolean { return true; }
export function main(): void {
  let o: (() => boolean) | null = null;
  [1].forEach((v: i32): void => { o = k; });
  if (o !== null) {
    if (o) { o(); }
  }
}
