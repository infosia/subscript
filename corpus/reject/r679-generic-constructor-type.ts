// corpus: reject/r679-generic-constructor-type
// purpose: Reject a constructor default with an incompatible type.
// exercises: constructor, parameter-default
// questions: compiler.md §430
// tsc: rejects TS2322
// pin: checks without diagnostics (Red).
// expected-error: S100 at line 8
class C<T> { constructor(v: T, b: string = 7) {} }
function use(): void { new C(1); }
export function main(): void {}
