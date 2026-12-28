// corpus: accept/a569-json-nullable-value-class-parse
// purpose: Parses nullable value classes and reports a field mismatch.
// exercises: JSON.parse, nullable, value-class
// questions: none
// tsc: accepts; js-comparable: no C6: The parse failure messages are this project's.
@ValueType
class V { x: f32 = 2; y: i32 = 3; }
class D { v: V | null = null; n: i32 = 1; }
function show(d: D): void {
  const q = d.v; if (q !== null) { print(`${q.x}`); q.x = 5; }
  const w = d.v; if (w !== null) { print(`${w.x}`); } else { print("null"); }
}
export function main(): void {
  const text = '{"v":{"x":2,"y":3},"n":1}';
  const d = JSON.parse<D>(text); print(`${JSON.stringify(d) === text}`); show(d);
  show(JSON.parse<D>('{"v":null,"n":1}'));
  print(JSON.stringify(JSON.parse<(V | null)[]>('[{"x":2,"y":3},null]')));
  try { JSON.parse<D>('{"v":{"x":"bad","y":3},"n":1}'); }
  catch (e) { if (e instanceof TypeError) { print(e.message); } }
}
