// corpus: trap/t126-regex-test-after-free-q6
// purpose: Dev-JIT traps on a regex test after free.
// exercises: Context.free, freed-handle-diagnostics
// questions: Q6, compiler.md §423
// tier-policy: dev-JIT traps with freed-handle diagnostics enabled; ship-C-AOT behavior is deliberately unspecified
// expected-trap: use-after-delete at the RegExp.test call

export function main(): void {
  const r = new RegExp("x");
  Context.free(r);
  print("before regex test");
  r.test("x");
}
