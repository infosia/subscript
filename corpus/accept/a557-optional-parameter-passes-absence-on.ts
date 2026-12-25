// corpus: accept/a557-optional-parameter-passes-absence-on
// purpose: compiler.md §412: an optional parameter passes its absence on.
// exercises: optional-parameter, forwarding, nullish, interface, async
// questions: compiler.md §412 rules 1-5
// tsc: accepts; js-comparable: yes
function ValueType<T>(value: T): T { return value; }
enum Mode { First, Second }
@ValueType
class Span {
  value: i32;
  constructor(value: i32) { this.value = value; }
}
function pair(a?: u64, b?: u64): string {
  return `${a === undefined ? "none" : `${a}`} ${b === undefined ? "none" : `${b}`}`;
}
function forward(a?: u64, b?: u64): string { return pair(a, b); }
function fallback(x?: u64): u64 { return x ?? 7; }
function store(x?: u64): u64 { x ??= 9; return x; }
interface I { m(): string; }
class C implements I {
  label: string;
  constructor(x?: u64) { this.label = pair(x); }
  m(x?: u64): string { return pair(x); }
  static describe(mode?: Mode, span?: Span): string {
    return `${mode === undefined ? "none" : `${mode}`} ${span === undefined ? -1 : span.value}`;
  }
}
function call<T extends I>(value: T): string { return value.m(); }
function methods(x?: u64, mode?: Mode, span?: Span): string {
  const c = new C(x);
  return `${c.label} / ${c.m(x)} / ${C.describe(mode, span)}`;
}
async function later(x?: u64): Promise<string> {
  await Context.suspend();
  return pair(x);
}
async function relay(x?: u64): Promise<string> { return await later(x); }
export async function main(): Promise<void> {
  print(forward());
  print(forward(1));
  print(forward(undefined, 2));
  print(forward(1, 2));
  print(`${fallback()} ${fallback(0)} ${store()} ${store(0)}`);
  print(methods());
  print(methods(0, Mode.First, new Span(3)));
  print(call(new C()));
  print(await relay());
  print(await relay(0));
}
