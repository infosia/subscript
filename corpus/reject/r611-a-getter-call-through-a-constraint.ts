// corpus: reject/r611-a-getter-call-through-a-constraint
// purpose: A constraint getter call checks the argument type.
// exercises: accessor, generic, indirect-call
// questions: compiler.md §396 rule 2
// tsc: rejects TS2345; js-comparable: no
// expected-error: S100 at line 8
interface I { get g(): (n: i32) => i32; }
function q<T extends I>(t: T): i32 { return t.g(true); }
export function main(): void {}
