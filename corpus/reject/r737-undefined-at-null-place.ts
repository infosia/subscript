// corpus: reject/r737-undefined-at-null-place
// purpose: Pin the undefined value boundary.
// exercises: undefined, assignment, conditional
// questions: compiler.md §450
// tsc: rejects TS2322
// expected-error: S100, the assignment expects
class A { x: i32 = 7; }
function gn(): A | null { return null; }
export function main(): void { let a = gn(); a = undefined; }
