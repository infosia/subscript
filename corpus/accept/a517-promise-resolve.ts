// corpus: accept/a517-promise-resolve
// purpose: Promise.resolve gives a handle with the value of its argument, as a call of an async function that returns its parameter.
// exercises: Promise.resolve, async-function, held-handle, promise-all, promise-race, nullable, u8
// questions: compiler.md §366 rules 1, 2, 3, 4, and 7, §166, §350
// tsc: accepts; js-comparable: yes
//
// `pick` has no `async`: it returns `Promise.resolve` on one path and an
// async call on the other. `small` gives a `u8` from the place of its
// `return` (rule 3). `slow` takes two turns before its completion, so in
// the race the `Promise.resolve` element completes first, in each tier
// and under node.
//
// Cost: no loop. Measured on arm64: `subscript run` (dev JIT, debug CLI,
// compile included) 0.10 s; the ship binary 0.00 s after its first launch.
class Box {
  value: i32;
  constructor(value: i32) { this.value = value; }
}

async function tick(): Promise<void> {}

async function slow(v: i32): Promise<i32> {
  await tick();
  await tick();
  return v;
}

function pick(ready: boolean, v: i32): Promise<i32> {
  if (ready) {
    return Promise.resolve(v);
  }
  return slow(v);
}

function small(): Promise<u8> {
  return Promise.resolve(200);
}

export async function main(): Promise<void> {
  const ready = await pick(true, 1);
  const later = await pick(false, 2);
  print(`pick ${ready} ${later}`);
  const one = await Promise.resolve(1);
  print(`await ${one}`);
  const text = await Promise.resolve("text");
  print(`string ${text}`);
  const box = await Promise.resolve(new Box(3));
  print(`class ${box.value}`);
  const none = await Promise.resolve<Box | null>(null);
  print(`nullable ${none === null}`);
  const byte = await small();
  print(`u8 ${byte}`);
  await Promise.resolve();
  print("void");
  const both = await Promise.all([Promise.resolve(4), slow(5)]);
  print(`all ${both[0]} ${both[1]}`);
  const first = await Promise.race([slow(6), Promise.resolve(7)]);
  print(`race ${first}`);
  const held = Promise.resolve(8);
  print("held");
  const value = await held;
  print(`held ${value}`);
}
