// corpus: accept/a567-json-value-class-operands
// purpose: JSON helpers accept value class operands through each expression form.
// exercises: JSON, functions, methods
// questions: Q9
// tsc: accepts; js-comparable: yes
@ValueType
class V {
  x: f32 = 0;
  s(): string { return JSON.stringify(this); }
  get text(): string { return JSON.stringify(this); }
  lambda(): string { const f = (): string => JSON.stringify(this); return f(); }
}
@ValueType
class C { x: f32 = 0; constructor() { print(JSON.stringify(this)); } }
export function main(): void {
  const v = new V(); print(v.s());
  const n: V | null = new V(); if (n !== null) { print(JSON.stringify(n)); }
  print(v.text); print(v.lambda()); const c = new C();
}
