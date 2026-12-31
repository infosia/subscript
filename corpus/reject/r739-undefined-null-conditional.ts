// corpus: reject/r739-undefined-null-conditional
// purpose: Pin the undefined value boundary.
// exercises: undefined, assignment, conditional
// questions: compiler.md §450
// tsc: accepts
// expected-error: S011, `T | null | undefined` has no representation
class A { x: i32 = 7; }
function gn(): A | null { return null; }
export function main(): void { const k: i32 = 1; const a = k > 0 ? undefined : gn(); }
