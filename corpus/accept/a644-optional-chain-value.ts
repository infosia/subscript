// corpus: accept/a644-optional-chain-value
// purpose: Optional chain values preserve absence and evaluate receivers once.
// exercises: optional-chain, undefined, storage, truth-tests
// questions: compiler.md §456
// js-comparable: yes
// tsc: accepts
@ValueType class V { x: i32 = 1; }
class B { x: i32 = 7; }
class A {
  v: V | undefined = new V();
  k: B = new B();
  f: B | undefined = undefined;
  next: A | undefined = undefined;
  s: string = "yes";
  xs: B[] = [new B()];
  me(): B { return this.k; }
}
class H { b: B | undefined; }
let stored: B | undefined = undefined;
let effects: i32 = 0;
function receiver(a: A | undefined): A | undefined { effects += 1; return a; }
function result(a: A | undefined): B | undefined { return a?.k; }
function read(b: B | undefined): void { print(`${b === undefined}`); }
function optional(b?: B): void { print(`${b === undefined}`); }
function exercise(a: A | undefined): void {
  print(`${a?.v === undefined}`);
  const inferred = a?.k;
  const annotated: B | undefined = a?.k;
  read(inferred); read(annotated); read(result(a)); read(a?.k); optional(a?.k);
  let local: B | undefined = undefined; local = a?.k; read(local);
  const h = new H(); h.b = a?.k; read(h.b);
  stored = a?.k; read(stored);
  print(`${a?.k ? 1 : 0}`);
  if (a?.k) { print("present"); } else { print("absent"); }
  print(`${a?.k !== undefined}`);
  read(effects === 0 ? a?.k : a?.me());
  read(a?.next?.k); read(a?.me()); read(a?.f);
  print(`${a?.s === undefined}`); print(`${a?.xs === undefined}`);
  read(receiver(a)?.k); print(`${effects}`);
}
export function main(): void { const a = new A(); a.next = new A(); exercise(a); exercise(undefined); }
