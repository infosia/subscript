// corpus: accept/a527-store-to-a-fixed-array-binding-from-a-staying-lambda
// purpose: A lambda that stays in its function reads and stores the storage of a FixedArray binding of that function.
// exercises: lambda, capture, array-callback, map-foreach, fixed-array, reference-class
// questions: compiler.md §375 rules 1, 2, 5, and 6, collisions.md C2 and C5
// tsc: accepts; js-comparable: yes
//
// A store to an element of a FixedArray binding is an assignment of the
// binding for the capture rule. A lambda that stays in its function
// captures the binding by reference, so it reads and stores the storage
// of the binding, as JavaScript does.

class Box {
  n: i32;
  constructor(n: i32) {
    this.n = n;
  }
}

export function main(): void {
  const xs: i32[] = [1, 2, 3];

  const sum: FixedArray<i32, 2> = [0, 0];
  xs.forEach((x: i32): void => {
    sum[0] += x;
    sum[1] = x;
  });
  print(`const ${sum[0]} ${sum[1]}`);

  let count: FixedArray<i32, 2> = [10, 20];
  xs.forEach((x: i32): void => {
    count[1] += x * 10;
  });
  print(`let ${count[0]} ${count[1]}`);

  const grid: FixedArray<FixedArray<i32, 2>, 2> = [
    [0, 0],
    [0, 0],
  ];
  xs.forEach((x: i32): void => {
    grid[1][0] += x;
    grid[0][1]++;
  });
  print(`grid ${grid[0][0]} ${grid[0][1]} ${grid[1][0]} ${grid[1][1]}`);

  const boxes: FixedArray<Box, 2> = [new Box(1), new Box(2)];
  xs.forEach((x: i32): void => {
    if (x === 3) {
      boxes[0] = new Box(7);
    }
  });
  print(`slot ${boxes[0].n} ${boxes[1].n}`);

  const seen: FixedArray<i32, 1> = [5];
  let before: i32 = 0;
  [1].forEach((x: i32): void => {
    before = seen[0] + x;
  });
  seen[0] = 40;
  let after: i32 = 0;
  [1].forEach((x: i32): void => {
    after = seen[0] + x;
  });
  print(`between ${before} ${after}`);

  const once: FixedArray<i32, 2> = [1, 1];
  ((): void => {
    once[0] = 7;
  })();
  const read: i32 = ((): i32 => once[0] + once[1])();
  print(`at once ${once[0]} ${read}`);

  const nest: FixedArray<i32, 1> = [0];
  [1, 2].forEach((x: i32): void => {
    [10, 20].forEach((y: i32): void => {
      nest[0] += x * y;
    });
  });
  print(`nested ${nest[0]}`);

  const red: FixedArray<i32, 1> = [0];
  const total: i32 = xs.reduce((acc: i32, x: i32): i32 => {
    red[0] += 100;
    return acc + x;
  }, 0);
  print(`reduce ${total} ${red[0]}`);

  const mapped: FixedArray<i32, 1> = [0];
  const doubled: i32[] = xs.map((x: i32): i32 => {
    mapped[0] += x;
    return x * 2 + mapped[0];
  });
  print(`map ${doubled.join(",")} ${mapped[0]}`);

  const m = new Map<string, i32>();
  m.set("a", 1);
  m.set("b", 2);
  const keyed: FixedArray<i32, 2> = [0, 0];
  m.forEach((v: i32, k: string): void => {
    keyed[v - 1] = v * 5 + k.length;
  });
  print(`map forEach ${keyed[0]} ${keyed[1]}`);
}
