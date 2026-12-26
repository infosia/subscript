// corpus: trap/t125-double-free-closure-q6
// purpose: Dev-JIT traps on a second closure free.
// exercises: Context.free, freed-handle-diagnostics
// questions: Q6, compiler.md §423
// tier-policy: dev-JIT traps with freed-handle diagnostics enabled; ship-C-AOT behavior is deliberately unspecified
// expected-trap: double-delete at the second Context.free call

function mk(n: i32): () => i32 { return (): i32 => n; }
export function main(): void {
  const f = mk(1);
  Context.free(f);
  print("before second free");
  Context.free(f);
}
