// corpus: accept/a522-interop-const-of-mirror-constants
// purpose: A const of an operation on mirror constants of the C header is the literal of its value in each literal place.
// exercises: interop-constants, typed-mirror-constant, float-mirror-constant, numeric-literal-const, literal-operation, constant-place
// questions: Q13, compiler.md §370 rules 1, 3, and 4
// compiler.md §370: debug dev + ship: 0.63 s; 1 C build.
// tsc: accepts; js-comparable: no Q13: The host C boundary has no JavaScript shim.
// `interop.h` defines the `SubAccess` flags `SUB_ACCESS_READ = 0x1`,
// `SUB_ACCESS_WRITE = 0x2`, and `SUB_ACCESS_EXEC = 0x4`, the float
// constant `SUB_FLOAT_SCALE = 0.1f`, and the macro `SUB_MACRO_BIT (1u << 4)`. The
// mirror declares them as `SubAccess & 1`, `SubAccess & 2`, `SubAccess &
// 4` with `type SubAccess = u64`, `f32 & 0.1`, and `u32 & 16`. A `const`
// of an operation on them has the value of the operation in the type of
// the declaration (`u64`, `f32`, and `u32`).
// `SubAccess` is `u64`, so the `u64` place and the `SubAccess` argument
// read the binding, and so does the `f32` place of `TWICE`. The `u32`,
// `u8`, `f64`, `u16`, `i64`, and array places hold the rule: each
// reference there is the literal of the value in the type of its place.

const ALL = SUB_ACCESS_READ | SUB_ACCESS_WRITE;
const TWICE = SUB_FLOAT_SCALE * 2;
const WIDE = SUB_MACRO_BIT << 1;

function takeAccess(access: SubAccess): SubAccess {
  return access;
}

export function main(): void {
  const all64: u64 = ALL;
  const all32: u32 = ALL;
  const all8: u8 = ALL;
  print(`${all64} ${all32} ${all8} ${takeAccess(ALL)}`);
  const twice64: f64 = TWICE;
  const twice32: f32 = TWICE;
  print(`${twice64} ${twice32}`);
  const wide16: u16 = WIDE;
  const wide64: i64 = WIDE;
  print(`${wide16} ${wide64}`);
  const EVERY = ALL | SUB_ACCESS_EXEC;
  const every8: u8 = EVERY;
  const flags: u8[] = [ALL, EVERY];
  print(`${every8} ${flags.join(",")}`);
}
