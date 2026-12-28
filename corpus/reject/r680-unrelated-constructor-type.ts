// corpus: reject/r680-unrelated-constructor-type
// purpose: Reject a constructor default with an incompatible type.
// exercises: constructor, parameter-default
// questions: compiler.md §430
// tsc: rejects TS2741
// pin: checks without diagnostics (Red).
// expected-error: S005 at line 10
class D { d: i32 = 1; }
class E { e: string = "x"; }
class C { constructor(b: E = new D()) {} }
export function main(): void {}
