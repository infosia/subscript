// corpus: accept/a568-json-nullable-value-class-stringify
// purpose: Serializes nullable value classes.
// exercises: JSON.stringify, nullable, value-class
// questions: none
// tsc: accepts; js-comparable: yes
@ValueType
class V { x: f32 = 2; y: i32 = 3; }
class D { v: V | null = null; n: i32 = 1; }
class Outer { d: D = new D(); }
function root(v: V | null): void { print(JSON.stringify(v)); }
export function main(): void {
  const d = new D(); d.v = new V(); print(JSON.stringify(d));
  d.v = null; print(JSON.stringify(d));
  root(new V()); root(null);
  const a: (V | null)[] = [new V(), null]; print(JSON.stringify(a));
  const outer = new Outer(); outer.d.v = new V(); print(JSON.stringify(outer));
}
