// corpus: accept/a532-null-as-in-a-module-global
// purpose: At the top level of a module, a declaration of a global with `null as T | null` gives no null fact, a store of a value ends the fact, and a function body starts with no fact.
// exercises: nullable-reference, narrowing-flow, module-global, top-level-statement
// questions: compiler.md §379 rules 1 to 3, §378 rules 7 and 10, collisions.md C7
// tsc: accepts; js-comparable: yes
//
// The statements at the top level of a module are one flow. TypeScript
// reads a global as `null` after a declaration with a plain `null`, and
// a call that fills the global does not change that. The declaration
// that a call fills is `null as A | null`. A store of a value after a
// plain `null` ends the fact. A function body starts with no fact, so a
// test in a function after a call that fills the global is correct.

class A {
  x: i32;
  constructor(x: i32) {
    this.x = x;
  }
}

let filled: A | null = null as A | null;

function fillFilled(): void {
  filled = new A(7);
}

fillFilled();
if (filled !== null) {
  print(`filled: ${filled.x}`);
} else {
  print("filled: null");
}

let replaced: A | null = null;
replaced = new A(12);
if (replaced !== null) {
  print(`replaced: ${replaced.x}`);
} else {
  print("replaced: null");
}

let later: A | null = null;

function fillLater(): void {
  later = new A(23);
}

function readLater(): i32 {
  fillLater();
  if (later !== null) {
    return later.x;
  }
  return -1;
}

print(`later: ${readLater()}`);

export function main(): void {
  print(`main: ${readLater()}`);
}
