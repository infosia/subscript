// corpus: reject/r738-read-after-undefined-write
// purpose: Pin the undefined value boundary.
// exercises: undefined, assignment, conditional
// questions: compiler.md §450
// tsc: rejects TS18048
// expected-error: S011
class A { x: i32 = 7; }
function gu(): A | undefined { return undefined; }
export function main(): void { let a = gu(); a = undefined; print(`${a.x}`); }
