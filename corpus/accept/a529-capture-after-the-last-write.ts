// corpus: accept/a529-capture-after-the-last-write
// purpose: A lambda captures a binding with a write by value when no write can run after the lambda starts.
// exercises: lambda, capture, closure, for-loop, while-loop, do-while, for-of, switch, try-catch, generator, async-function, async-arrow, fixed-array, nullable-reference, narrowing, array-callback
// questions: compiler.md §376 rules 3 to 6, 9, and 11, collisions.md C5
// tsc: accepts; js-comparable: yes
//
// Each binding below has a write, and each write is before the lambda
// that captures the binding. No write can run after the lambda starts,
// so the copy of the capture holds the value that a reference holds.

class A {
  x: i32;
  constructor(x: i32) {
    this.x = x;
  }
}

function mk(c: boolean): A | null {
  return c ? new A(7) : null;
}

function clamp(n: i32): () => i32 {
  if (n < 0) {
    n = 0;
  }
  return (): i32 => n;
}

function branch(c: boolean): () => i32 {
  let x: i32 = 0;
  if (c) {
    x = 1;
  }
  const g = (): i32 => x;
  return g;
}

function field(c: boolean): () => i32 {
  let a: A | null = null;
  a = mk(c);
  if (a === null) {
    return (): i32 => -1;
  }
  const g = (): i32 => a.x;
  return g;
}

function pick(k: i32): () => i32 {
  let x: i32 = 0;
  switch (k) {
    case 1:
      x = 10;
      break;
    case 2:
      x = 20;
    default:
      x += 30;
  }
  return (): i32 => x;
}

function risky(c: boolean): i32 {
  if (c) {
    throw new Error("risky");
  }
  return 1;
}

function guarded(c: boolean): () => i32 {
  let x: i32 = 0;
  try {
    x = 1;
    risky(c);
    x = 2;
  } catch (e) {
    x += 3;
  } finally {
    x += 100;
  }
  return (): i32 => x;
}

function* steps(): Generator<i32> {
  let x: i32 = 1;
  x = 2;
  yield x;
  const g = (): i32 => x * 10;
  yield g();
}

async function tick(): Promise<i32> {
  return 1;
}

async function later(): Promise<() => i32> {
  let x: i32 = 3;
  x += 4;
  const t: i32 = await tick();
  return (): i32 => x + t;
}

function either(c: boolean): () => i32 {
  let x: i32;
  if (c) {
    x = 1;
  } else {
    x = 2;
  }
  return (): i32 => x;
}

function kept(c: boolean): i32 {
  let a: A | null = null;
  a = mk(c);
  if (a === null) {
    return -1;
  }
  let s: i32 = 0;
  [1, 2].forEach((v: i32): void => {
    s += a.x + v;
  });
  return s;
}

export async function main(): Promise<void> {
  print(`clamp ${clamp(-3)()} ${clamp(4)()}`);
  print(`branch ${branch(true)()} ${branch(false)()}`);

  let acc: i32 = 0;
  [1, 2, 3].forEach((x: i32): void => {
    acc += x;
  });
  const total = (): i32 => acc;
  print(`forEach ${total()}`);

  const heads: (() => i32)[] = [];
  for (let i: i32 = 0; i < 3; i++) {
    heads.push((): i32 => i);
  }
  print(`head ${heads[0]()} ${heads[1]()} ${heads[2]()}`);

  const table: FixedArray<i32, 4> = [0, 0, 0, 0];
  for (let i: i32 = 0; i < 4; i++) {
    table[i] = i * i;
  }
  const lookup = (i: i32): i32 => table[i];
  print(`table ${lookup(1)} ${lookup(2)} ${lookup(3)}`);

  print(`field ${field(true)()} ${field(false)()}`);

  let y: i32 = 0;
  y = 1;
  const h = async (): Promise<i32> => y;
  print(`async arrow ${await h()}`);

  let k: i32 = 0;
  k = 3;
  const before: (() => i32)[] = [];
  for (const v of [1, 2, 3]) {
    before.push((): i32 => k + v);
  }
  print(`before loop ${before[0]()} ${before[1]()} ${before[2]()}`);

  const bodies: (() => i32)[] = [];
  for (let j: i32 = 0; j < 2; j++) {
    let t: i32 = j;
    t += 10;
    bodies.push((): i32 => t);
  }
  let w: i32 = 0;
  while (w < 2) {
    let t: i32 = w;
    t += 20;
    bodies.push((): i32 => t);
    w++;
  }
  let d: i32 = 0;
  do {
    let t: i32 = d;
    t += 30;
    bodies.push((): i32 => t);
    d++;
  } while (d < 2);
  for (let v of [4, 5]) {
    v *= 2;
    bodies.push((): i32 => v);
  }
  let bodyText: string = "";
  for (const f of bodies) {
    bodyText = bodyText + `${f()};`;
  }
  print(`body ${bodyText}`);

  const written: (() => i32)[] = [];
  for (let i: i32 = 0; i < 6; i++) {
    i++;
    written.push((): i32 => i);
  }
  print(`head written ${written[0]()} ${written[1]()} ${written[2]()}`);

  print(`switch ${pick(1)()} ${pick(2)()} ${pick(3)()}`);
  print(`try ${guarded(true)()} ${guarded(false)()}`);

  let stepText: string = "";
  for (const v of steps()) {
    stepText = stepText + `${v};`;
  }
  print(`generator ${stepText}`);

  const late = await later();
  print(`await ${late()}`);

  let n: i32 = 0;
  n++;
  n += 5;
  --n;
  const twice = (): i32 => n * 2;
  print(`update ${twice()}`);

  let m: i32 = 0;
  ((): void => {
    m = 9;
  })();
  const readM = (): i32 => m;
  print(`at once ${readM()}`);

  print(`each path ${either(true)()} ${either(false)()}`);

  let base: i32 = 0;
  base = 2;
  const inner: (() => i32)[] = [];
  [1, 2, 3].forEach((x: i32): void => {
    inner.push((): i32 => base + x);
  });
  print(`in callback ${inner[0]()} ${inner[1]()} ${inner[2]()}`);

  print(`kept ${kept(true)} ${kept(false)}`);
}
