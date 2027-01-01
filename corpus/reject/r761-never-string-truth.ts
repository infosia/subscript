// corpus: reject/r761-never-string-truth
// purpose: A never string truth test gives one diagnostic with two written-test corrections.
// exercises: null, narrowing, callback, truth
// questions: compiler.md §454
// tsc: accepts
// expected-error: S100
class A { x: i32 = 1; }
function k(): boolean { return true; }
export function main(): void {
  let o: (string) | null = null;
  ["x"].forEach((v: string): void => { o = v; });
  if (o !== null) {
    if (o) {}
  }
}
