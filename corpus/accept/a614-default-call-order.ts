// corpus: accept/a614-default-call-order
// purpose: Check call-time defaults (compiler.md §439 rule 3).
// observable: Operand order, omitted arguments, and call counts.
// exercises: initializer, stored-operand
// questions: compiler.md §439
// tsc: accepts; js-comparable: yes
let calls: i32 = 0;
function operand(label: string): string | null { calls += 1; print(`${label}:${calls}`); return null; }
function f(a: string = operand("function") ?? "f", b: string = operand(a) ?? a): string { return b; }
class C {
  value: string;
  constructor(v: string = operand("constructor") ?? "c") { this.value = v; }
  method(v: string = operand("method") ?? "m"): string { return v; }
  static method(v: string = operand("static") ?? "s"): string { return v; }
}
function* gen(v: string = operand("generator") ?? "g"): Generator<string> { print("step"); yield v; }
async function af(v: string = operand("async") ?? "a"): Promise<string> { return v; }
function generic<T>(x: T, v: string = operand("generic") ?? "t"): string { return v; }
const L = (v: string = operand("module lambda") ?? "l"): string => v;
const AL = async (v: string = operand("async lambda") ?? "al"): Promise<string> => v;
export async function main(): Promise<void> {
  print(f()); print(f("x", "y"));
  const c = new C(); const d = new C("given"); print(c.value); print(d.value);
  print(c.method()); print(c.method("given")); print(C.method()); print(C.method("given"));
  const g = gen(); const h = gen("given"); print(`created:${calls}`);
  for (const v of g) { print(v); } for (const v of h) { print(v); }
  const a = af(); const b = af("given"); print(`called:${calls}`); print(await a); print(await b);
  print(generic<i32>(1)); print(generic<i32>(1, "given")); print(L()); print(L("given"));
  const local = (v: string = operand("local lambda") ?? "local"): string => v;
  print(local()); print(local("given")); print(await AL()); print(await AL("given"));
  print(`total:${calls}`);
}
