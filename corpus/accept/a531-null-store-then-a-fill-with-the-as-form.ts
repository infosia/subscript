// corpus: accept/a531-null-store-then-a-fill-with-the-as-form
// purpose: A store of `null as T | null` to a field, a global, or a static field gives no null fact, so a call that fills the place and a null test give the value.
// exercises: nullable-reference, narrowing, narrowing-flow, class-field, module-global, static-field, array-callback, for-of
// questions: compiler.md §378 rules 1, 2, 4, 7, and 10, collisions.md C7
// tsc: accepts; js-comparable: yes
//
// TypeScript reads a place as `null` after a store of a plain `null`,
// and a call that fills the place does not change that. Each store
// below that a call fills is `null as A | null`. A store of a value
// after a plain `null` ends the fact, and so does a store in a loop.

class A {
  x: i32;
  constructor(x: i32) {
    this.x = x;
  }
}

class Holder {
  a: A | null = null;
  best: A | null = null;
  kept: A | null = new A(5);

  fill(): void {
    this.a = new A(11);
  }

  refill(): i32 {
    this.a = null as A | null;
    this.fill();
    if (this.a !== null) {
      return this.a.x;
    }
    return -1;
  }

  replace(): i32 {
    this.a = null;
    this.a = new A(12);
    if (this.a !== null) {
      return this.a.x;
    }
    return -1;
  }

  search(xs: A[]): i32 {
    this.best = null;
    for (const x of xs) {
      if (this.best === null || x.x > this.best.x) {
        this.best = x;
      }
    }
    if (this.best !== null) {
      return this.best.x;
    }
    return -1;
  }

  readKept(): i32 {
    if (this.kept !== null) {
      return this.kept.x;
    }
    return -1;
  }
}

class Cache {
  static last: A | null = null;

  static fill(): void {
    Cache.last = new A(31);
  }
}

let g: A | null = null;
let top: A | null = null;

function fillHolder(h: Holder): void {
  h.a = new A(21);
}

function fillGlobal(): void {
  g = new A(41);
}

function holderField(): i32 {
  const h = new Holder();
  h.a = null as A | null;
  fillHolder(h);
  if (h.a !== null) {
    return h.a.x;
  }
  return -1;
}

function globalPlace(): i32 {
  g = null as A | null;
  fillGlobal();
  if (g !== null) {
    return g.x;
  }
  return -1;
}

function staticPlace(): i32 {
  Cache.last = null as A | null;
  Cache.fill();
  if (Cache.last !== null) {
    return Cache.last.x;
  }
  return -1;
}

function globalSearch(xs: A[]): i32 {
  top = null;
  for (const x of xs) {
    if (top === null || x.x < top.x) {
      top = x;
    }
  }
  if (top !== null) {
    return top.x;
  }
  return -1;
}

function callbackReads(xs: i32[]): i32 {
  const h = new Holder();
  h.a = null;
  let total: i32 = 0;
  xs.forEach((v: i32): void => {
    if (h.a !== null) {
      total += h.a.x;
    }
    total += v;
  });
  return total;
}

export function main(): void {
  const h = new Holder();
  print(`field: ${h.refill()}`);
  print(`replace: ${h.replace()}`);
  const xs: A[] = [new A(3), new A(9), new A(4)];
  print(`search: ${h.search(xs)}`);
  print(`empty search: ${h.search([])}`);
  print(`initializer: ${h.readKept()}`);
  print(`local field: ${holderField()}`);
  print(`global: ${globalPlace()}`);
  print(`static: ${staticPlace()}`);
  print(`global search: ${globalSearch(xs)}`);
  print(`callback: ${callbackReads([1, 2, 3])}`);
}
