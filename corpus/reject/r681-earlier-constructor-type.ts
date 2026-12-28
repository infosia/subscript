// corpus: reject/r681-earlier-constructor-type
// purpose: Reject a constructor default with an incompatible type.
// exercises: constructor, parameter-default
// questions: compiler.md §430
// tsc: rejects TS2322
// pin: checks without diagnostics (Red).
// expected-error: S100 at line 8
class C { s: string; constructor(n: i32, b: string = n) { this.s = b; } }
export function main(): void {}
