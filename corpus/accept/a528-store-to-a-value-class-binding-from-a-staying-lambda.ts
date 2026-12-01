// corpus: accept/a528-store-to-a-value-class-binding-from-a-staying-lambda
// purpose: A lambda that stays in its function reads and stores the storage of a value class binding of that function. Each copy that C2 names stays a copy.
// exercises: lambda, capture, array-callback, value-class, nested-field, fixed-array, this, parameter, for-of
// questions: compiler.md §375 rules 3 to 6, 8, 10, and 12, collisions.md C2 and C5
// tsc: accepts
// js-comparable: no C2: The ValueType decorator has no JavaScript shim, a pass copies, the variable of a for-of copies the element, and an assignment to a const copies.
@ValueType
class V {
  x: i32 = 0;
  y: i32 = 0;

  bump(): void {
    this.x += 10;
  }

  twice(): void {
    this.bump();
    this.bump();
  }

  sum(): i32 {
    return this.x + this.y;
  }
}

@ValueType
class Inner {
  a: i32 = 0;
}

@ValueType
class Outer {
  i: Inner = new Inner();
  k: i32 = 0;
}

function addInto(p: V, xs: i32[]): i32 {
  xs.forEach((x: i32): void => {
    p.x += x;
  });
  return p.x;
}

export function main(): void {
  const xs: i32[] = [1, 2, 3];

  const w = new V();
  xs.forEach((x: i32): void => {
    w.x += x;
  });
  print(`field ${w.x}`);

  let o = new Outer();
  xs.forEach((x: i32): void => {
    o.i.a += x;
    o.k++;
  });
  print(`nested ${o.i.a} ${o.k}`);

  const vs: FixedArray<V, 2> = [new V(), new V()];
  xs.forEach((x: i32): void => {
    vs[1].y += x;
  });
  print(`fixed ${vs[0].y} ${vs[1].y}`);

  const m = new V();
  [1, 2].forEach((x: i32): void => {
    m.bump();
  });
  print(`method ${m.x}`);

  const t = new V();
  [1].forEach((x: i32): void => {
    t.twice();
  });
  print(`through ${t.x}`);

  const caller = new V();
  caller.x = 1;
  const got: i32 = addInto(caller, xs);
  print(`param ${got} ${caller.x}`);

  const list: V[] = [new V(), new V()];
  for (const e of list) {
    xs.forEach((x: i32): void => {
      e.y += x;
    });
    print(`element ${e.y}`);
  }
  print(`after loop ${list[0].y} ${list[1].y}`);

  const src = new V();
  src.x = 3;
  const c = src;
  const show = (): i32 => c.x;
  src.x = 50;
  print(`copy ${show()} ${src.x}`);

  const r = w;
  const total = (): i32 => r.sum() + 1;
  print(`read ${total()}`);
}
