// corpus: reject/r773-json-undefined-generic-instance
// purpose: JSON rejects a top-level undefined spelling after generic substitution.
// exercises: JSON.stringify, generics, undefined
// questions: compiler.md §458
// tsc: accepts
// expected-error: S012
class A { n: i32 = 1; }
function g(): A | undefined { return undefined; }
function show<T>(a: T): string { return JSON.stringify(a); }
export function main(): void { print(show(g())); }
