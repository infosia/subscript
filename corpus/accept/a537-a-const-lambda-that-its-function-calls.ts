// corpus: accept/a537-a-const-lambda-that-its-function-calls
// purpose: A const lambda that its function only calls can change the locals.
// exercises: lambda, capture, recursion, generator, async-function, narrowing
// questions: compiler.md §387 rules 1 to 13, collisions.md C5
// tsc: accepts; js-comparable: yes
// compiler.md §387 rule 13: the three-tier test holds the value type field store.
class A { x: i32 = 7; }
function mk(): A | null { return new A(); }
function parameter(n: i32): i32 {
  const bump = (): void => { n++; }; bump(); return n;
}
function order(reverse: boolean): i32 {
  let n: i32 = 0;
  if (reverse) {
    const outer = (): void => { inner(); };
    const inner = (): void => { n++; };
    outer();
  } else {
    const inner = (): void => { n++; };
    const outer = (): void => { inner(); };
    outer();
  }
  return n;
}
class Counter {
  run(): i32 { let n: i32 = 0; const bump = (): void => { n++; }; bump(); return n; }
}
function* steps(): Generator<i32> {
  let n: i32 = 0; const bump = (): void => { n++; };
  bump(); yield n; bump(); yield n;
}
async function later(): Promise<i32> {
  let n: i32 = 0; const bump = (): void => { n++; };
  bump(); await Promise.resolve(); bump(); return n;
}
export async function main(): Promise<void> {
  let n: i32 = 0;
  const bump = (): void => { n++; };
  bump(); bump(); print(`counter ${n}`);
  for (let i: i32 = 0; i < 4; i++) { bump(); }
  print(`loop ${n}`);
  [1, 2].forEach((x: i32): void => { bump(); });
  print(`callback ${n}`);
  const add = (d: i32): i32 => { n += d; return n; };
  print(`result ${add(2)}`);
  let depth: i32 = 0;
  const recurse = (k: i32): void => { depth++; if (k > 0) { recurse(k - 1); } };
  recurse(3); print(`recursion ${depth}`);
  print(`order ${order(false)} ${order(true)}`);
  let total: i32 = 0;
  for (let i: i32 = 0; i < 3; i++) {
    let local: i32 = i;
    const next = (): void => { local++; }; next(); total += local;
  }
  print(`body ${total}`);
  print(`parameter ${parameter(4)}`);
  let a: A | null = mk();
  const clear = (): void => { a = null; }; clear();
  if (a !== null) { print(`unexpected ${a.x}`); } else { print("null"); }
  let f: () => i32 = (): i32 => 0;
  const store = (): void => { f = (): i32 => 9; }; store(); print(`function ${f()}`);
  let value: i32 = 0;
  const write = (): void => { value++; };
  const read = (): i32 => value;
  write(); print(`reader ${read()}`); write(); print(`reader ${read()}`);
  print(`method ${new Counter().run()}`);
  for (const s of steps()) { print(`generator ${s}`); }
  print(`async ${await later()}`);
}
