// corpus: reject/r590-a-global-read-after-a-null-declaration-at-the-top-level
// purpose: At the top level of a module, TypeScript reads a global as `null` after a declaration with `null`, and a call that fills the global does not change that.
// exercises: nullable-reference, narrowing-flow, module-global, top-level-statement
// questions: compiler.md §379 rules 1, 2, and 4, §378 rules 8 and 9, collisions.md C7
// tsc: rejects TS2339
// expected-error: S011 at line 20, TypeScript reads `gt` as `null` here, after the store of `null` at line 12, and a call or a callback does not change that; write `null as T | null` in that store

class A {
  x: i32 = 1;
}

let gt: A | null = null;

function fill(): void {
  gt = new A();
}

fill();
if (gt !== null) {
  print(`${gt.x}`);
}

export function main(): void {}
