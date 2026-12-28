// corpus: trap/t131-json-nullable-value-class-non-finite
// purpose: Reports the second call position for a boxed non-finite number.
// exercises: JSON.stringify, nullable, caller positions
// questions: none
// expected-trap: JsonNumber at 14:9
// tier-policy: all three tiers must report the same trap tuple and pre-fault stdout
@ValueType
class V { x: f32 = 2; y: i32 = 3; }
class D { v: V | null = null; n: i32 = 1; }
function first(d: D): void {
  print(JSON.stringify(d));
}
function later(d: D): void {
  print(JSON.stringify(d));
}
export function main(): void {
  const d = new D(); d.v = new V(); first(d);
  const v = new V(); v.x = Infinity as f32; d.v = v; later(d);
}
