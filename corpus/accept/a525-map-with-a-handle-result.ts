// corpus: accept/a525-map-with-a-handle-result
// purpose: `map` takes a callback that returns a handle, and its result is an array of handles.
// exercises: async-arrow, async-function, promise-all, held-handle, fixed-array, try-catch, function-value
// questions: compiler.md §373 rules 1 to 7, collisions.md C5
// tsc: accepts; js-comparable: yes
//
// Each `map` below makes one handle for each element. The result array
// owns each handle, and `Promise.all` reads them in order.

class Box {
  n: i32;
  constructor(n: i32) {
    this.n = n;
  }
}

async function dbl(x: i32): Promise<i32> {
  return x * 2;
}

async function note(x: i32): Promise<void> {
  print(`note ${x}`);
}

async function label(x: i32): Promise<string> {
  return `<${x}>`;
}

async function boxed(x: i32): Promise<Box> {
  return new Box(x + 100);
}

async function checked(x: i32): Promise<i32> {
  if (x === 2) {
    throw new Error(`bad ${x}`);
  }
  return x;
}

async function scaled(xs: i32[], factor: i32): Promise<i32[]> {
  const jobs: Promise<i32>[] = xs.map(async (x: i32): Promise<i32> => x * factor);
  return await Promise.all(jobs);
}

export async function main(): Promise<void> {
  const xs: i32[] = [1, 2, 3];
  const k: i32 = 10;

  const a: Promise<i32>[] = xs.map(async (x: i32): Promise<i32> => (await dbl(x)) + k);
  const b: Promise<i32>[] = xs.map((x: i32): Promise<i32> => dbl(x));
  const c: Promise<i32>[] = xs.map(dbl);
  print((await Promise.all(a)).join(","));
  print((await Promise.all(b)).join(","));
  print((await Promise.all(c)).join(","));

  print((await scaled(xs, 7)).join(","));
  print((await Promise.all(xs.map(async (x: i32): Promise<i32> => x + k))).join(","));

  await Promise.all(xs.map(note));
  print((await Promise.all(xs.map(label))).join(""));
  const boxes: Box[] = await Promise.all(xs.map(boxed));
  print(`${boxes[0].n} ${boxes[2].n}`);

  const none: i32[] = [];
  const empty: Promise<i32>[] = none.map(dbl);
  print(`empty ${empty.length} ${(await Promise.all(empty)).length}`);

  const fixed: FixedArray<i32, 2> = [4, 5];
  print((await Promise.all(fixed.map(dbl))).join(","));

  const f: (x: i32) => Promise<i32> = dbl;
  print((await Promise.all(xs.map(f))).join(","));

  try {
    await Promise.all(xs.map(checked));
    print("no error");
  } catch (e) {
    if (e instanceof Error) {
      print(`caught ${e.message}`);
    }
  }
}
