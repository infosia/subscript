// corpus: reject/r753-never-copy-method
// purpose: A method call of an inferred copy of a never-typed local.
// exercises: null, narrowing, callback
// questions: compiler.md §453
// tsc: rejects TS2339
// expected-error: S011
export function main(): void {
  let a: string | null = null;
  ["f"].forEach((v: string): void => { a = v; });
  if (a !== null) {
    const s = a;
    print(s.toUpperCase());
  }
}
