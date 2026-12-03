// corpus: accept/a542-a-getter-call-through-a-constraint
// purpose: A constraint getter call reads the function before the arguments.
// exercises: accessor, generic, indirect-call, async
// questions: compiler.md §396 rules 1 to 3
// tsc: accepts; js-comparable: yes
let log: string = "";
let reads: i32 = 0;
function arg(): i32 { log += "A"; return 4; }
function add(n: i32): i32 { log += "C"; return n + 1; }
function twice(n: i32): i32 { log += "C"; return n * 2; }
interface I { get g(): (n: i32) => i32; }
class K implements I {
  get g(): (n: i32) => i32 { reads += 1; log += "G"; return add; }
}
class L implements I {
  get g(): (n: i32) => i32 { reads += 1; log += "G"; return twice; }
}
function make(): K { log += "M"; return new K(); }
function q<T extends I>(t: T): i32 { return t.g(arg()); }
interface AsyncI { get g(): (n: i32) => Promise<i32>; }
async function later(n: i32): Promise<i32> { log += "C"; return n + 10; }
class AsyncK implements AsyncI {
  get g(): (n: i32) => Promise<i32> { reads += 1; log += "G"; return later; }
}
async function aq<T extends AsyncI>(t: T): Promise<i32> { return await t.g(arg()); }
export async function main(): Promise<void> {
  const first = q(make());
  print(`first=${first} reads=${reads} log=${log}`);
  log = "";
  const second = q(new L());
  print(`second=${second} reads=${reads} log=${log}`);
  log = "";
  const third = await aq(new AsyncK());
  print(`async=${third} reads=${reads} log=${log}`);
}
