// corpus: accept/a518-numeric-literal-const
// purpose: A numeric literal const is its literal in each literal place, and an operation on literals has the type of its place.
// exercises: numeric-literal-const, contextual-literal, sized-numerics, literal-operation
// questions: compiler.md §367 rules 1, 2, 6, 8, and 10, §364 rule 4a
// tsc: accepts; js-comparable: yes
//
// `K`, `H`, `NEG`, and `KK` are module constants, and `L` is a local
// constant. Each reference takes the type that its place gives the
// literal of its value. An operation whose operands are literals takes
// the type of its place for each operand.

const K = 64;
const H = 0.5;
const NEG = -3;
const KK = K;

function take8(value: u8): u8 {
  return value;
}

function take32(value: u32): u32 {
  return value;
}

class Box {
  n: u16 = K;
  m: u32 = KK;
}

export function main(): void {
  const L = 7;
  const k8: u8 = K;
  const k32: u32 = K;
  const k64: i64 = K;
  const kf: f32 = K;
  print(`K ${k8} ${k32} ${k64} ${kf}`);
  const l8: u8 = L;
  const l32: u32 = L;
  const l64: i64 = L;
  const lf: f32 = L;
  print(`L ${l8} ${l32} ${l64} ${lf}`);
  const kk8: u8 = KK;
  const kk32: u32 = KK;
  const kk64: i64 = KK;
  const kkf: f32 = KK;
  print(`KK ${kk8} ${kk32} ${kk64} ${kkf}`);
  const n8: i8 = NEG;
  const n16: i16 = NEG;
  const n64: i64 = NEG;
  const nf: f32 = NEG;
  print(`NEG ${n8} ${n16} ${n64} ${nf}`);
  const hf: f32 = H;
  print(`H ${hf}`);
  print(`argument ${take8(K)} ${take8(L)} ${take32(KK)}`);
  const box = new Box();
  print(`field ${box.n} ${box.m}`);
  const xs: u8[] = [K, L, KK];
  print(`array ${xs.length} ${xs[0]} ${xs[1]} ${xs[2]}`);
  let q: u8 = 1;
  q += K;
  q -= L;
  print(`compound ${q}`);
  const t = q > 50;
  const pick: u8 = t ? K : L;
  const other: u8 = t ? L : K;
  print(`conditional ${pick} ${other}`);
  const a: u32 = K | 1;
  const b: u32 = 1 | 2;
  const c: u32 = 1 << 3;
  const d: u32 = K * 2 + L;
  const e: i64 = -NEG;
  const f: u32 = (1 | 2) << L;
  print(`operation ${a} ${b} ${c} ${d} ${e} ${f}`);
  const g: f64 = K / 4;
  const h = K / 4;
  print(`divide ${g} ${h}`);
}
