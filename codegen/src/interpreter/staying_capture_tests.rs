//! A capture by reference in the three tiers, for the forms that the
//! corpus does not hold (compiler.md §374.2 item 4): a generator as the
//! function, a collection in a callback and in a `sort` comparator while
//! the frame slot holds the only reference, a value type with a field
//! store and a whole store, a method with `this`, recursion, and a
//! function value that a callback stores in a binding of the function
//! (§374 rule 14). A value type binding with a store to its storage is
//! captured by reference (§375.2 item 6): a generator and an async
//! function as the function, a `sort` comparator, recursion, and a
//! collection in a callback while the binding holds a `FixedArray` of a
//! reference class. A lambda that is not a staying lambda captures a
//! binding with no write after it by value (§376.2 item 4): a value
//! class with a field store and with a method store, a value class
//! binding of a loop body, an async handle, a class instance with a
//! collection between the capture and the call, and recursion.
//!
//! Cost (debug): two checker calls, one interpreter run, one reload
//! session, and one C build; measured 2.32 s.

use super::counted_measurement_tests::outcome_with_output_in_three_tiers;

const PROGRAM: &str = r#"class Box {
  v: i32;
  constructor(v: i32) {
    this.v = v;
  }
}
@ValueType
class V2 {
  x: f64 = 0;
  y: f64 = 0;
}
@ValueType
class V3 {
  x: i32 = 0;
}
class Acc {
  total: i32 = 0;
  add(xs: i32[]): i32 {
    let local: i32 = 0;
    xs.forEach((x: i32): void => {
      local += x;
      this.total += x;
    });
    return local;
  }
}
function* sums(xs: i32[]): Generator<i32> {
  let acc: i32 = 0;
  xs.forEach((x: i32): void => {
    acc += x;
  });
  yield acc;
  xs.forEach((x: i32): void => {
    acc += x * 10;
  });
  yield acc;
}
function churn(): void {
  for (let i: i32 = 0; i < 200; i++) {
    const t = new Box(i);
  }
}
function* valueSums(): Generator<i32> {
  const w = new V3();
  [1, 2].forEach((x: i32): void => {
    w.x += x;
  });
  yield w.x;
  [3].forEach((x: i32): void => {
    w.x += x;
  });
  yield w.x;
}
async function valueLater(): Promise<i32> {
  const w = new V3();
  [1, 2].forEach((x: i32): void => {
    w.x += x;
  });
  await Context.suspend();
  [3].forEach((x: i32): void => {
    w.x += x;
  });
  return w.x;
}
function valueDepth(n: i32): i32 {
  const w = new V3();
  [1, 2].forEach((x: i32): void => {
    w.x += x;
    if (n > 0) {
      w.x += valueDepth(n - 1);
    }
  });
  return w.x;
}
function depth(n: i32): i32 {
  let acc: i32 = 0;
  [1, 2].forEach((x: i32): void => {
    acc += x;
    if (n > 0) {
      acc += depth(n - 1);
    }
  });
  return acc;
}
function valueField(): () => i32 {
  const w = new V3();
  w.x = 5;
  return (): i32 => w.x;
}
@ValueType
class V4 {
  x: i32 = 0;
  bump(): void {
    this.x += 10;
  }
}
function valueMethod(): () => i32 {
  const w = new V4();
  w.bump();
  w.bump();
  const g = (): i32 => w.x;
  return g;
}
async function job(n: i32): Promise<i32> {
  await Context.suspend();
  return n;
}
async function handleLater(): Promise<() => Promise<i32>> {
  let p: Promise<i32> = job(1);
  await p;
  p = job(5);
  return async (): Promise<i32> => await p;
}
async function handles(): Promise<string> {
  let q: Promise<i32> = job(1);
  await q;
  q = job(2);
  const readQ = async (): Promise<i32> => await q;
  const later = await handleLater();
  return `${await readQ()} ${await later()}`;
}
function countDown(n: i32): i32 {
  let r: i32 = n;
  r += 1;
  const g = (): i32 => (n > 0 ? countDown(n - 1) : 0) + r;
  return g();
}
@ValueType
class Receiver385 {
  n: i32 = 0;
  add(xs: i32[]): void { xs.forEach((x: i32): void => { this.n += x; }); }
  sum(xs: i32[]): i32 { return xs.reduce((a: i32, x: i32): i32 => a + x + this.n, 0); }
  bump(): void { this.n += 10; }
  bumps(): void { [1, 2].forEach((x: i32): void => { this.bump(); }); }
  read(): i32 { return ((): i32 => this.n + 1)(); }
  collected(): void { [2].forEach((x: i32): void => { this.n += x; churn(); Context.collect(); }); }
  throws(): void { [3].forEach((x: i32): void => { this.n += x; throw new Error("receiver"); }); }
  recurse(n: i32): void { [1].forEach((x: i32): void => { this.n += x; if (n > 0) { this.recurse(n - 1); } }); }
  nested(): void { [1].forEach((x: i32): void => { [2].forEach((y: i32): void => { this.n += y; }); }); }
}
export async function main(): Promise<void> {
  const receiver385 = new Receiver385();
  receiver385.add([1, 2, 3]);
  print(`${receiver385.n}`);
  print(`${receiver385.sum([1, 2])} ${receiver385.n}`);
  receiver385.bumps();
  print(`${receiver385.n}`);
  print(`${receiver385.read()} ${receiver385.n}`);

  receiver385.collected();
  try { receiver385.throws(); } catch (e) { print(`caught ${receiver385.n}`); }
  receiver385.recurse(2);
  receiver385.nested();
  print(`receiver ${receiver385.n}`);
  for (const s of sums([1, 2])) {
    print(`gen ${s}`);
  }
  let keep: Box = new Box(-1);
  let text: string = "";
  [3, 5, 7].forEach((x: i32): void => {
    keep = new Box(x * 10);
    text = text + `${x}`;
    churn();
    Context.collect();
    print(`keep ${keep.v} ${text}`);
  });
  churn();
  Context.collect();
  print(`after ${keep.v} ${text}`);
  const words: string[] = ["b", "a", "c"];
  let log: string = "";
  let last: Box = new Box(0);
  words.sort((a: string, b: string): i32 => {
    log = log + a + b;
    last = new Box(last.v + 1);
    churn();
    Context.collect();
    return a.charCodeAt(0) - b.charCodeAt(0);
  });
  print(`sort ${words.join("")} ${log.length > 0} ${last.v > 0}`);
  let v: V2 = new V2();
  [1, 2, 3].forEach((k: i32): void => {
    v.x += k as f64;
  });
  [5].forEach((k: i32): void => {
    const w = new V2();
    w.x = v.x;
    w.y = k as f64;
    v = w;
  });
  print(`value ${v.x} ${v.y}`);
  const a = new Acc();
  print(`method ${a.add([1, 2])} ${a.add([3])} ${a.total}`);
  print(`depth ${depth(3)}`);
  let f: () => i32 = (): i32 => 0;
  [3, 5, 7].forEach((x: i32): void => {
    const y: i32 = x * 100;
    f = (): i32 => y;
  });
  print(`number ${f()}`);
  let h: () => i32 = (): i32 => 0;
  [3, 5, 7].forEach((x: i32): void => {
    const b: Box = new Box(x);
    h = (): i32 => b.v;
  });
  churn();
  Context.collect();
  print(`instance ${h()}`);
  const base: i32 = 4;
  let k: () => i32 = (): i32 => 0;
  [1].forEach((x: i32): void => {
    k = (): i32 => base * 10;
  });
  print(`const ${k()}`);
  let g: () => i32 = (): i32 => 0;
  ((): void => {
    const z: i32 = 41;
    g = (): i32 => z + 1;
  })();
  print(`at once ${g()}`);
  let m: () => i32 = (): i32 => 0;
  [6].forEach((x: i32): void => {
    const local = (): i32 => x * 2;
    m = local;
  });
  print(`local ${m()}`);
  const fm = new Map<i32, () => i32>();
  fm.set(1, (): i32 => 9);
  let p: () => i32 = (): i32 => 0;
  fm.forEach((cb: () => i32, key: i32): void => {
    p = cb;
  });
  print(`param ${p()}`);
  for (const s of valueSums()) {
    print(`value gen ${s}`);
  }
  print(`value async ${await valueLater()}`);
  const order = new V3();
  const ns: i32[] = [3, 1, 2];
  ns.sort((a: i32, b: i32): i32 => {
    order.x++;
    return a - b;
  });
  print(`value sort ${order.x > 0} ${ns.join(",")}`);
  print(`value depth ${valueDepth(3)}`);
  const slots: FixedArray<Box, 2> = [new Box(0), new Box(0)];
  [1, 2].forEach((x: i32): void => {
    slots[x - 1] = new Box(x * 10);
    churn();
    Context.collect();
    print(`slot ${slots[0].v} ${slots[1].v}`);
  });
  churn();
  Context.collect();
  print(`slots ${slots[0].v} ${slots[1].v}`);
  print(`value field ${valueField()()} ${valueMethod()()}`);
  const bodies: (() => i32)[] = [];
  for (let i: i32 = 0; i < 3; i++) {
    const w = new V3();
    w.x = i * 7;
    bodies.push((): i32 => w.x);
  }
  print(`value body ${bodies[0]()} ${bodies[1]()} ${bodies[2]()}`);
  print(`handle ${await handles()}`);
  Context.collect();
  let bx: Box = new Box(1);
  bx = new Box(8);
  const readBox = (): i32 => bx.v;
  churn();
  Context.collect();
  print(`collect ${readBox()}`);
  print(`count down ${countDown(3)}`);
}
"#;

/// The output of `node` for `PROGRAM`, checked by hand.
const OUTPUT: &[u8] = b"6\n15 6\n26\n27 26\ncaught 31\nreceiver 36\ngen 3\ngen 33\nkeep 30 3\nkeep 50 35\nkeep 70 357\nafter 70 357\nsort abc true true\nvalue 6 5\nmethod 3 3 6\ndepth 45\nnumber 700\ninstance 7\nconst 40\nat once 42\nlocal 12\nparam 9\nvalue gen 3\nvalue gen 6\nvalue async 6\nvalue sort true 1,2,3\nvalue depth 45\nslot 10 0\nslot 10 20\nslots 10 20\nvalue field 5 20\nvalue body 0 7 14\nhandle 2 5\ncollect 8\ncount down 10\n";

#[test]
fn a_capture_by_reference_agrees_in_the_three_tiers() {
    outcome_with_output_in_three_tiers("staying-capture", PROGRAM, 0, false, Some(OUTPUT));
}
