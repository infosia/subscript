// corpus: reject/r661-a-global-with-no-annotation-reads-the-null-fact
// purpose: A global initializer reads the null fact at its declaration.
// exercises: nullable-reference, narrowing-flow, module-global
// questions: compiler.md §418 rules 1 and 2, §378 rule 9
// tsc: rejects TS2339
// expected-error: S011 at line 11, TypeScript keeps the null fact for `gt` from the store at line 10. Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared field or binding stores, and direct returns accept the narrowed place. Write `null as T | null` in that store.

class A { x: i32 = 1; }

let gt: A | null = null;
const v = gt !== null ? gt.x : 0;

export function main(): void {}
