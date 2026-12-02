// corpus: accept/a530-fact-after-a-staying-lambda-that-reads
// purpose: A narrowing fact of a binding holds after a staying lambda that reads the binding and does not write it.
// exercises: lambda, capture, closure, for-of, nullable-reference, narrowing, narrowing-flow, array-callback
// questions: compiler.md §377 rules 1 and 2, collisions.md C5
// tsc: accepts; js-comparable: yes
//
// Each binding below has a write at another place, so each staying
// lambda captures it by reference. No lambda holds a write of it, so
// the fact after the test holds after the lambda.

class A {
  x: i32;
  constructor(x: i32) {
    this.x = x;
  }
}

function mk(c: boolean): A | null {
  return c ? new A(7) : null;
}

function writeBefore(c: boolean): void {
  let a: A | null = null;
  a = mk(c);
  if (a === null) {
    print("before: null");
    return;
  }
  const xs: i32[] = [1, 2];
  xs.forEach((x: i32): void => {
    print(`before: in ${a.x + x}`);
  });
  print(`before: after ${a.x}`);
}

function writeAfter(c: boolean): void {
  let a: A | null = mk(c);
  let n: i32 = 0;
  if (a !== null) {
    const xs: i32[] = [1, 2, 3];
    xs.forEach((x: i32): void => {
      n += a === null ? 0 : 1;
    });
    print(`after: ${n} ${a.x}`);
    a = mk(!c);
  }
  print(`after: end ${a === null}`);
}

function inLoop(c: boolean): void {
  let a: A | null = mk(c);
  if (a !== null) {
    const xs: i32[] = [1, 2];
    const ys: i32[] = [3];
    for (const x of xs) {
      ys.forEach((y: i32): void => {
        print(`loop: ${x} ${y} ${a === null}`);
      });
      print(`loop: ${a.x + x}`);
    }
  }
  a = mk(!c);
  print(`loop: end ${a === null}`);
}

function atOnce(c: boolean): void {
  let a: A | null = mk(c);
  if (a !== null) {
    const r: i32 = ((): i32 => (a === null ? 0 : 1))();
    print(`at once: ${r} ${a.x}`);
  }
  a = mk(!c);
  print(`at once: end ${a === null}`);
}

function nested(c: boolean): void {
  let a: A | null = mk(c);
  if (a !== null) {
    const xs: i32[] = [1, 2];
    const ys: i32[] = [10];
    xs.forEach((x: i32): void => {
      ys.forEach((y: i32): void => {
        print(`nested: ${x + y} ${a === null}`);
      });
    });
    print(`nested: ${a.x}`);
  }
  a = mk(!c);
  print(`nested: end ${a === null}`);
}

function mapReduce(c: boolean): void {
  let a: A | null = mk(c);
  if (a !== null) {
    const xs: i32[] = [1, 2, 3];
    const ys: i32[] = xs.map((x: i32): i32 => (a === null ? x : x * 2));
    const sum: i32 = xs.reduce((acc: i32, x: i32): i32 => acc + (a === null ? 0 : x), 0);
    print(`map: ${ys[0]} ${ys[1]} ${ys[2]} ${a.x}`);
    print(`reduce: ${sum} ${a.x}`);
  }
  a = mk(!c);
  print(`map: end ${a === null}`);
}

export function main(): void {
  writeBefore(true);
  writeBefore(false);
  writeAfter(true);
  writeAfter(false);
  inLoop(true);
  inLoop(false);
  atOnce(true);
  atOnce(false);
  nested(true);
  nested(false);
  mapReduce(true);
  mapReduce(false);
}
