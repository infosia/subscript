// corpus: reject/r591-a-global-read-after-a-call-at-the-top-level
// purpose: At the top level of a module, a call ends the non-null fact of a module `let` global, as it does in a function body.
// exercises: nullable-reference, shared-location-narrowing, module-global, top-level-statement
// questions: compiler.md §380 rules 1 and 3, §124, collisions.md C17
// tsc: accepts
// expected-error: S011 at line 24, `A | null` may be null here; narrow with a null check first

class A {
  x: i32 = 1;
}

function mk(): A | null {
  return null;
}

let gt: A | null = mk();

function note(): void {
  gt = null;
}

gt = new A();
note();
print(`${gt.x}`);

export function main(): void {}
