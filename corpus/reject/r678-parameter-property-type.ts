// corpus: reject/r678-parameter-property-type
// purpose: Reject a constructor default with an incompatible type.
// exercises: constructor, parameter-default
// questions: compiler.md §430
// tsc: rejects TS2322
// pin: checks without diagnostics (Red).
// expected-error: S100 at line 8
class C { constructor(public s: string = 5) {} }
export function main(): void {}
