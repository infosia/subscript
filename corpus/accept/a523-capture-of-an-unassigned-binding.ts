// corpus: accept/a523-capture-of-an-unassigned-binding
// purpose: A lambda captures a parameter or a `let` that no assignment names, as it captures a `const`.
// exercises: capture, parameter-capture, async-arrow, lambda, shadowing
// questions: compiler.md §371 rules 1, 2, 3, 5, 5a, and 5b, collisions.md C5
// tsc: accepts; js-comparable: yes
//
// Each lambda below captures a parameter or a `let` local that no
// assignment names in its declaring function. The lambda captures the
// value at its evaluation, and the binding keeps that value.

function scaler(step: i32): () => i32 {
  return (): i32 => step * 2;
}

function sums(xs: i32[], offset: i32): i32 {
  let base: i32 = 100;
  let total: i32 = 0;
  for (const x of xs) {
    const add = (): i32 => x + offset + base;
    total += add();
  }
  return total;
}

function shifted(xs: i32[], delta: i32): string {
  xs.forEach((x: i32): void => {
    print(`${x + delta}`);
  });
  const ys: i32[] = xs.map((x: i32): i32 => x * delta);
  return ys.join(",");
}

async function tick(): Promise<void> {}

async function greet(count: i32, name: string): Promise<string> {
  let suffix: string = "!";
  const job = async (): Promise<string> => {
    await tick();
    return `${name}${suffix} x${count}`;
  };
  return await job();
}

class Counter {
  readonly read: () => i32;
  constructor(start: i32) {
    this.read = (): i32 => start + 1;
  }
  plus(k: i32): i32 {
    const f = (): i32 => k + this.read();
    return f();
  }
}

function outer(a: i32): i32 {
  const middle = (b: i32): i32 => {
    const inner = (): i32 => a * 10 + b;
    return inner();
  };
  return middle(4);
}

function withDefault(limit: i32 = 9): i32 {
  const f = (): i32 => limit - 1;
  return f();
}

function fromDefault(k: i32, f: () => i32 = (): i32 => k + 100): i32 {
  return f();
}

class Defaults {
  read: () => i32;
  constructor(k: i32, f: () => i32 = (): i32 => k * 2) {
    this.read = f;
  }
  apply(k: i32, f: () => i32 = (): i32 => k - 1): i32 {
    return f();
  }
}

function twice(cb: () => i32, again: () => i32 = cb): i32 {
  return cb() + again();
}

function hidden(): i32 {
  let n: i32 = 1;
  n = 2;
  {
    let n: i32 = 30;
    const f = (): i32 => n + 5;
    return f();
  }
}

export async function main(): Promise<void> {
  print(`${scaler(21)()}`);
  print(`${sums([1, 2, 3], 10)}`);
  print(shifted([1, 2, 3], 3));
  print(await greet(3, "hi"));
  const counter = new Counter(6);
  print(`${counter.plus(4)}`);
  print(`${outer(3)}`);
  print(`${withDefault()}`);
  print(`${withDefault(5)}`);
  print(`${hidden()}`);
  print(`${fromDefault(7)} ${fromDefault(7, (): i32 => 0)}`);
  const defaults = new Defaults(4);
  const given = new Defaults(4, (): i32 => 3);
  print(`${defaults.read()} ${given.read()}`);
  print(`${defaults.apply(9)} ${defaults.apply(9, (): i32 => 5)}`);
  const scaled = (k: i32, g: () => i32 = (): i32 => k * 4): i32 => g();
  print(`${scaled(2)} ${outer(1)} ${scaled(5)} ${scaled(7)} ${withDefault()} ${scaled(9)}`);
  const base: i32 = 6;
  print(`${twice((): i32 => base)} ${outer(2)} ${twice((): i32 => base + 1)}`);
}
