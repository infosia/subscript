// corpus: reject/r772-sort-undefined-element
// purpose: JavaScript sorts undefined elements without the comparator.
// exercises: sort, undefined
// questions: compiler.md §458
// tsc: accepts
// expected-error: S014
class A { n: i32 = 1; }
function g(): A | undefined { return undefined; }
export function main(): void {
  const xs: (A | undefined)[] = [g()];
  xs.sort((a: A | undefined, b: A | undefined): i32 => 0);
}
