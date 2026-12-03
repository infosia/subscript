// corpus: reject/r612-a-nonfunction-getter-through-a-constraint
// purpose: A constraint getter of a nonfunction type cannot be called.
// exercises: accessor, generic, indirect-call
// questions: compiler.md §396 rule 3
// tsc: rejects TS6234; js-comparable: no
// expected-error: S100 at line 8
interface I { get g(): i32; }
function q<T extends I>(t: T): i32 { return t.g(); }
export function main(): void {}
