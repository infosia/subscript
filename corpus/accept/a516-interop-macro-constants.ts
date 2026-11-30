// corpus: accept/a516-interop-macro-constants
// purpose: bind emits an integer macro of the C header as a mirror constant with the type and the value that clang gives it.
// exercises: interop-constants, macro-constant, typed-mirror-constant, u32-bitwise, constant-place
// questions: Q13, compiler.md §365
// compiler.md §365: debug dev + ship: 0.80 s; 1 C build.
// tsc: accepts; js-comparable: no Q13: The host C boundary has no JavaScript shim.
// `interop.h` defines `SUB_MACRO_COUNT 6`, `SUB_MACRO_BIT (1u << 4)`, and
// `SUB_MACRO_NEG -12`. The mirror declares them as `i32 & 6`, `u32 & 16`,
// and `i32 & -12` (compiler.md §365 rules 1-3).

export function main(): void {
  print(`${SUB_MACRO_COUNT} ${SUB_MACRO_BIT} ${SUB_MACRO_NEG}`);
  let sum: i32 = 0;
  for (let i: i32 = 0; i < SUB_MACRO_COUNT; i++) {
    sum += i;
  }
  print(`${sum}`);
  const flags: u32 = SUB_MACRO_BIT | 3;
  print(`${flags}`);
  const below: i32 = SUB_MACRO_NEG - 3;
  print(`${below}`);
}
