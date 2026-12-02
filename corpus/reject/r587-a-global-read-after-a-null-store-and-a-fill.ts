// corpus: reject/r587-a-global-read-after-a-null-store-and-a-fill
// purpose: TypeScript reads a module global as `null` after a store of `null`, and a call that fills the global does not change that.
// exercises: nullable-reference, narrowing-flow, module-global
// questions: compiler.md §378 rules 1, 5, 8, and 9, collisions.md C7
// tsc: rejects TS2339
// expected-error: S011 at line 22, TypeScript reads `g` as `null` here, after the store of `null` at line 19, and a call or a callback does not change that; write `null as T | null` in that store

class A {
  x: i32 = 1;
}

let g: A | null = null;

function fill(): void {
  g = new A();
}

function read(): i32 {
  g = null;
  fill();
  if (g !== null) {
    return g.x;
  }
  return 0;
}

export function main(): void {
  print(`${read()}`);
}
