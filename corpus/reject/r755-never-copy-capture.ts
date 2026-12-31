// corpus: reject/r755-never-copy-capture
// purpose: A member read in a lambda capturing an inferred never copy.
// exercises: null, narrowing, callback
// questions: compiler.md §453
// tsc: rejects TS2339
// expected-error: S011
export function main(): void {
  let a: string | null = null;
  ["f"].forEach((v: string): void => { a = v; });
  if (a !== null) {
    const s = a;
    const f = (): i32 => { return s.length; };
    print(`${f()}`);
  }
}
