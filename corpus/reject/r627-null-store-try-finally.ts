// corpus: reject/r627-null-store-try-finally
// purpose: compiler.md §401 rule 1 preserves the normal null exit.
// exercises: narrowing, finally
// questions: compiler.md §401 rules 1 to 3
// tsc: rejects TS2339; js-comparable: no
// expected-error: S011 at line 11
class A { x: i32 = 7; }
class H { a: A | null = new A(); }
function f(h: H, c: boolean): i32 { let v: A | null = new A();
  try { if (c) { return 0; } v = null; } finally { print("f"); }
  return v !== null ? v.x : 0;
}
export function main(): void { print(`${f(new H(), false)}`); }
