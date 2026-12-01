// corpus: accept/a526-assignment-from-a-staying-lambda
// purpose: A lambda that stays in its function reads and assigns a binding of that function.
// exercises: lambda, capture, array-callback, map-foreach, set-foreach, fixed-array, try-catch, async-function, nullable-reference
// questions: compiler.md §374 rules 1 to 9, 14, and 18, collisions.md C5
// tsc: accepts; js-comparable: yes
//
// Each lambda below is the callback of a built-in, or the callee of a
// call. It stays in its function, so it captures each assigned binding
// by reference.

class Box {
  v: i32;
  constructor(v: i32) {
    this.v = v;
  }
}

function addAll(total: i32, xs: i32[]): i32 {
  xs.forEach((x: i32): void => {
    total += x;
  });
  return total;
}

async function tick(): Promise<i32> {
  return 1;
}

async function later(xs: i32[]): Promise<i32> {
  let acc: i32 = 0;
  xs.forEach((x: i32): void => {
    acc += x;
  });
  const t: i32 = await tick();
  [100].forEach((x: i32): void => {
    acc += x;
  });
  return acc + t;
}

export async function main(): Promise<void> {
  const xs: i32[] = [4, 9, 1, 6];

  let sum: i32 = 0;
  let max: i32 = -1;
  let count: i32 = 0;
  let text: string = "";
  xs.forEach((x: i32): void => {
    sum += x;
    if (x > max) {
      max = x;
    }
    count++;
    text = text + `${x};`;
  });
  print(`sum ${sum} max ${max} count ${count} text ${text}`);

  print(`param ${addAll(100, xs)}`);

  let last = null as Box | null;
  let big: Box = new Box(0);
  xs.forEach((x: i32): void => {
    last = new Box(x);
    if (x > big.v) {
      big = new Box(x);
    }
  });
  print(`big ${big.v}`);
  if (last !== null) {
    print(`last ${last.v}`);
  }

  let report: () => string = (): string => "none";
  xs.forEach((x: i32): void => {
    const seen: i32 = x * 10;
    report = (): string => `seen ${seen}`;
  });
  print(report());

  let outer: i32 = 0;
  for (const k of [1, 2]) {
    if (k > 0) {
      [10, 20].forEach((x: i32): void => {
        outer += x * k;
      });
    }
  }
  print(`outer ${outer}`);

  const grid: i32[][] = [[1, 2], [3], [4, 5, 6]];
  let nested: i32 = 0;
  grid.forEach((row: i32[]): void => {
    row.forEach((x: i32): void => {
      nested += x;
    });
    nested += 100;
  });
  print(`nested ${nested}`);

  let calls: i32 = 0;
  const squares: i32[] = xs.map((x: i32): i32 => {
    calls++;
    return x * x;
  });
  const odd: i32[] = xs.filter((x: i32): boolean => {
    calls += 10;
    return x % 2 === 1;
  });
  const total: i32 = xs.reduce((a: i32, x: i32): i32 => {
    calls += 100;
    return a + x;
  }, 0);
  const names: string[] = ["a", "b", "c"];
  const found = names.find((x: string): boolean => {
    calls += 1000;
    return x === "b";
  });
  const any: boolean = xs.some((x: i32): boolean => {
    calls += 10000;
    return x > 5;
  });
  const pairs: i32[] = xs.flatMap((x: i32): i32[] => {
    calls += 100000;
    return [x, -x];
  });
  print(`calls ${calls} ${squares.join(",")} ${odd.join(",")} ${total} ${found ?? "-"} ${any} ${pairs.length}`);

  const ys: i32[] = [3, 1, 2];
  let compared: boolean = false;
  ys.sort((a: i32, b: i32): i32 => {
    compared = true;
    return a - b;
  });
  print(`sorted ${ys.join(",")} ${compared}`);

  const m = new Map<string, i32>();
  m.set("a", 1);
  m.set("b", 2);
  const s = new Set<i32>();
  s.add(10);
  s.add(20);
  let mapped: i32 = 0;
  let keys: string = "";
  m.forEach((v: i32, k: string): void => {
    mapped += v;
    keys = keys + k;
  });
  s.forEach((v: i32): void => {
    mapped += v;
  });
  print(`map ${mapped} ${keys}`);

  let n: i32 = 1;
  ((): void => {
    n = n * 7;
  })();
  const r: i32 = ((): i32 => {
    n += 1;
    return n;
  })();
  print(`at once ${n} ${r}`);

  let seen: i32 = 0;
  [1, 2, 3, 4].forEach((x: i32): void => {
    seen += x;
    if (x > 2) {
      return;
    }
    seen += 100;
  });
  print(`seen ${seen}`);

  let partial: i32 = 0;
  try {
    [1, 2, 3].forEach((x: i32): void => {
      partial += x;
      if (x === 2) {
        throw new Error("stop");
      }
    });
  } catch (e) {
    print("caught");
  }
  print(`partial ${partial}`);

  print(`later ${await later(xs)}`);

  const fixed: FixedArray<i32, 3> = [1, 2, 3];
  let fixedSum: i32 = 0;
  fixed.forEach((x: i32): void => {
    fixedSum += x;
  });
  print(`fixed ${fixedSum}`);

  for (let i: i32 = 0; i < 3; i++) {
    [1].forEach((x: i32): void => {
      i += x;
    });
    print(`counter ${i}`);
  }
}
