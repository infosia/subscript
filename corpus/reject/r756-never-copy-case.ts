// corpus: reject/r756-never-copy-case
// purpose: A member read of a never-typed switch subject in a case body.
// exercises: null, narrowing, callback
// questions: compiler.md §453
// tsc: rejects TS2339
// expected-error: S011
export function main(): void {
  let a: string | null = null;
  ["f"].forEach((v: string): void => { a = v; });
  if (a !== null) {
    switch (a) {
      case "f":
        print(`${a.length}`);
        break;
      default:
        break;
    }
  }
}
