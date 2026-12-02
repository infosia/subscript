// corpus: accept/a535-a-return-of-a-field-after-a-null-store-and-a-fill
// purpose: A direct return uses the narrowed type after a null store and a fill.
// exercises: nullable-reference, narrowing-flow, class-field, module-global, array-callback
// questions: compiler.md §383 rules 1 to 5, collisions.md C7
// tsc: accepts; js-comparable: yes

class A { x: i32 = 7; }
class Holder {
  a: A | null = null;
  fill(full: boolean): void { this.a = full ? new A() : null; }
  first(full: boolean): A | null {
    this.a = null;
    this.fill(full);
    if (this.a !== null) { return this.a; } return null;
  }
  value(full: boolean): A {
    this.a = null;
    this.fill(full);
    if (this.a !== null) { return this.a; } return new A();
  }
  early(full: boolean): A | null {
    this.a = null;
    this.fill(full);
    if (this.a === null) { return null; } return this.a;
  }
  paren(full: boolean): A | null {
    this.a = null;
    this.fill(full);
    if (this.a !== null) { return (this.a); } return null;
  }
  lambda(full: boolean): A | null {
    g = null;
    fillG(full);
    const r = ((): A | null => { if (g !== null) { return g; } return null; })();
    return r;
  }
}
let g: A | null = null;
function fillG(full: boolean): void { g = full ? new A() : null; }
function globalPlace(full: boolean): A | null {
  g = null;
  fillG(full);
  if (g !== null) { return g; }
  return null;
}
function localPlace(full: boolean): A | null {
  let a: A | null = null;
  const xs: boolean[] = [full];
  xs.forEach((value: boolean): void => { a = value ? new A() : null; });
  if (a !== null) { return a; }
  return null;
}
function show(a: A | null): i32 { return a === null ? -1 : a.x; }
export function main(): void {
  const h = new Holder();
  print(`first true: ${show(h.first(true))}`);
  print(`first false: ${show(h.first(false))}`);
  print(`value true: ${show(h.value(true))}`);
  print(`value false: ${show(h.value(false))}`);
  print(`early true: ${show(h.early(true))}`);
  print(`early false: ${show(h.early(false))}`);
  print(`paren true: ${show(h.paren(true))}`);
  print(`paren false: ${show(h.paren(false))}`);
  print(`globalPlace true: ${show(globalPlace(true))}`);
  print(`globalPlace false: ${show(globalPlace(false))}`);
  print(`localPlace true: ${show(localPlace(true))}`);
  print(`localPlace false: ${show(localPlace(false))}`);
  print(`lambda true: ${show(h.lambda(true))}`);
  print(`lambda false: ${show(h.lambda(false))}`);
}
