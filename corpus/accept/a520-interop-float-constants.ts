// corpus: accept/a520-interop-float-constants
// purpose: bind emits a float constant, a double constant, and a floating macro of the C header as mirror constants of f32 and f64.
// exercises: interop-constants, float-mirror-constant, macro-constant, typed-mirror-constant, constant-place
// questions: Q13, compiler.md §368
// compiler.md §368: debug dev + ship: 0.61 s; 1 C build.
// tsc: accepts; js-comparable: no Q13: The host C boundary has no JavaScript shim.
// `interop.h` defines `static const float SUB_FLOAT_SCALE = 0.1f;`,
// `static const double SUB_FLOAT_TOLERANCE = -0.001;`, and `#define
// SUB_MACRO_PI 3.14159265358979323846`. The mirror declares them as
// `f32 & 0.1`, `f64 & -0.001`, and `f64 & 3.141592653589793` (compiler.md
// §368 rules 7-9). The value of `SUB_FLOAT_SCALE` is the `f32` value
// nearest 0.1, also in an `f64` place (rule 2).

function scaled(x: f32): f32 {
  return x * 4;
}

export function main(): void {
  const s32: f32 = SUB_FLOAT_SCALE;
  const s64: f64 = SUB_FLOAT_SCALE;
  print(`${s32} ${s64}`);
  const t32: f32 = SUB_FLOAT_TOLERANCE;
  const t64: f64 = SUB_FLOAT_TOLERANCE;
  print(`${t32} ${t64}`);
  const p32: f32 = SUB_MACRO_PI;
  const p64: f64 = SUB_MACRO_PI;
  print(`${p32} ${p64}`);
  const area: f64 = SUB_MACRO_PI * 2 * 2;
  print(`${area} ${SUB_FLOAT_SCALE * 3}`);
  print(`${scaled(SUB_FLOAT_SCALE)}`);
}
