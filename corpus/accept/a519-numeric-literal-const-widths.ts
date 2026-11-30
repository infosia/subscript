// corpus: accept/a519-numeric-literal-const-widths
// purpose: An operation on literals and numeric literal consts has the operation of the type of its place: a 64-bit shift, an integer division, and a wrap.
// exercises: numeric-literal-const, contextual-literal, sized-numerics, literal-operation, integer-division
// questions: compiler.md §367 rules 6, 7, and 8
// tsc: accepts; js-comparable: no C3: Integer division, a 64-bit shift, and a narrow wrap produce different output.
//
// The forms of `a518` whose `node` output is different. Each operand has
// the type of the place, and the operation is the operation of that type.

const K = 64;

export function main(): void {
  const L = 7;
  const wide: u64 = 1 << 40;
  const narrow = 1 << 3;
  print(`shift ${wide} ${narrow}`);
  const half: f64 = L / 2;
  const whole = L / 2;
  const cut: i32 = L / 2;
  print(`divide ${half} ${whole} ${cut}`);
  const wrap: u8 = K * 4 + 1;
  const top: i32 = 2147483647 + 1;
  const big: i64 = K * 100000000;
  print(`wrap ${wrap} ${top} ${big}`);
}
