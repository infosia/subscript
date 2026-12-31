// corpus: reject/r757-never-copy-let
// purpose: An inferred let copy of a never-typed local.
// exercises: null, narrowing, callback
// questions: compiler.md §453
// tsc: accepts
// expected-error: S011
export function main(): void {
  let a: string | null = null;
  ["f"].forEach((v: string): void => { a = v; });
  if (a !== null) {
    let s = a;
    print(s);
  }
}
