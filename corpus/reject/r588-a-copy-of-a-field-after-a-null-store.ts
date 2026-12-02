// corpus: reject/r588-a-copy-of-a-field-after-a-null-store
// purpose: A copy of a field that holds `null` holds `null` for TypeScript, so a member read of the copy after a null test is rejected.
// exercises: nullable-reference, narrowing-flow, class-field, method
// questions: compiler.md §378 rules 2, 8, and 9, collisions.md C7
// tsc: rejects TS2339
// expected-error: S011 at line 23, TypeScript reads `r` as `null` here, after the store of `null` at line 20, and a call or a callback does not change that; write `null as T | null` in that store

class A {
  x: i32 = 1;
}

class Holder {
  a: A | null = new A();

  fill(): void {
    this.a = new A();
  }

  read(): i32 {
    this.a = null;
    const r = this.a;
    this.fill();
    return r === null ? 0 : r.x;
  }
}

export function main(): void {
  print(`${new Holder().read()}`);
}
