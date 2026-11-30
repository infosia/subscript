// corpus: accept/a521-const-of-a-literal-operation
// purpose: A const of an operation on literals is the literal of its value in each literal place.
// exercises: numeric-literal-const, contextual-literal, sized-numerics, literal-operation
// questions: compiler.md §370 rules 1, 3, 4, and 5, §367 rule 2a
// tsc: accepts; js-comparable: yes
//
// Each `const` below has an operation of numeric literals and numeric
// literal constants as its initializer. The checker evaluates it in the
// type of the declaration, and a reference stands for the literal of the
// value. No value wraps, and no division has a remainder.

const K = 4;
const SUM = K + 3;
const PRODUCT = K * 2;
const SHIFT = 1 << K;
const MASK = 1 | 2 | K;
const NEG = -K;
const TWICE = PRODUCT * 2;
const HALF = 0.5 * 3;

function take8(value: u8): u8 {
  return value;
}

function take32(value: u32): u32 {
  return value;
}

export function main(): void {
  const L = 5;
  const LSUM = L + K;
  const LPRODUCT = L * 3;
  const LSHIFT = 2 << L;
  const LMASK = L | 8;
  const LNEG = -LSUM;
  const LNAMED = LPRODUCT + SUM;
  const LHALF = HALF * 2;

  const a8: u8 = SUM;
  const b8: u8 = PRODUCT;
  const c8: u8 = SHIFT;
  const d8: u8 = MASK;
  const e8: u8 = TWICE;
  print(`u8 ${a8} ${b8} ${c8} ${d8} ${e8}`);
  const f8: u8 = LSUM;
  const g8: u8 = LPRODUCT;
  const h8: u8 = LSHIFT;
  const i8v: u8 = LMASK;
  const j8: u8 = LNAMED;
  print(`u8 ${f8} ${g8} ${h8} ${i8v} ${j8}`);

  const a32: u32 = SUM;
  const b32: u32 = TWICE;
  const c32: u32 = LSHIFT;
  const d32: u32 = LNAMED;
  print(`u32 ${a32} ${b32} ${c32} ${d32}`);

  const a64: i64 = NEG;
  const b64: i64 = LNEG;
  const c64: i64 = SHIFT;
  const d64: i64 = LMASK;
  print(`i64 ${a64} ${b64} ${c64} ${d64}`);

  const af: f32 = PRODUCT;
  const bf: f32 = NEG;
  const cf: f32 = HALF;
  const df: f32 = LHALF;
  print(`f32 ${af} ${bf} ${cf} ${df}`);

  print(`argument ${take8(SHIFT)} ${take32(MASK)} ${take8(LNAMED)}`);

  const bytes: u8[] = [SUM, PRODUCT, LSUM, LMASK];
  const wide: i64[] = [NEG, LNEG, TWICE];
  print(`array ${bytes.join(",")} ${wide.join(",")}`);

  const small: u8 = 10;
  const big: i64 = 1000;
  const quarter: f32 = 0.25;
  const u = small + SUM;
  const v = big * TWICE;
  const w = quarter + HALF;
  const x = small - LSUM;
  print(`typed ${u} ${v} ${w} ${x}`);

  print(`declared ${SUM} ${NEG} ${HALF} ${LNAMED} ${LHALF}`);
}
