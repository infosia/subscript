// corpus: accept/a515-interop-typed-constants
// purpose: A mirror constant has the type of its C declaration: the members of a u32 and an i32 alias, and plain sized constants.
// exercises: interop-constants, typed-mirror-constant, flag-typedef, u32-bitwise, constant-place
// questions: Q13, Q18, compiler.md §364
// compiler.md §364: debug dev + ship: 0.84 s; 1 C build.
// tsc: accepts; js-comparable: no Q13: The host C boundary has no JavaScript shim.
// The mirror declares each constant as `declare const NAME: T & V;`. A
// reference takes the type that its place gives an integer literal, and
// the type `T` where a literal has `i32` (compiler.md §364 rule 4).

function withC(mask: SubTypedMask): SubTypedMask {
  return mask | SUB_TYPED_MASK_C;
}

export function main(): void {
  const f: SubTypedMask = SUB_TYPED_MASK_A | SUB_TYPED_MASK_B;
  print(`${f}`);
  print(`${withC(SUB_TYPED_MASK_A | SUB_TYPED_MASK_B)}`);
  let acc = SUB_TYPED_MASK_A;
  acc |= SUB_TYPED_MASK_C;
  print(`${acc}`);
  print(`${(f & SUB_TYPED_MASK_B) !== 0} ${(f & SUB_TYPED_MASK_C) !== 0}`);
  let sum: i32 = 0;
  for (let i: i32 = 0; i < SUB_TYPED_LIMIT; i++) {
    sum += i;
  }
  print(`${sum}`);
  const level: SubTypedLevel = SUB_TYPED_LEVEL_LOW;
  const offset: i32 = SUB_TYPED_OFFSET;
  print(`${level} ${offset}`);
  const all: u64 = SUB_TYPED_ALL;
  print(`${all}`);
  const small: u8 = SUB_TYPED_LIMIT;
  const wide: i64 = SUB_TYPED_LIMIT;
  print(`${small} ${wide}`);
  print(`byte=${SUB_TYPED_BYTE}`);
}
