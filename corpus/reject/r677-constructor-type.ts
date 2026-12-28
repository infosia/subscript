// corpus: reject/r677-constructor-type
// purpose: Reject a constructor default with an incompatible type.
// exercises: constructor, parameter-default
// questions: compiler.md §430
// tsc: rejects TS2322
// pin: checks without diagnostics (Red).
// expected-error: S100 at line 8
class C { s: string; constructor(b: string = 5) { this.s = b; } }
export function main(): void {}
