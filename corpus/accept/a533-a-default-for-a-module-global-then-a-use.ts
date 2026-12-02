// corpus: accept/a533-a-default-for-a-module-global-then-a-use
// purpose: At the top level of a module, a store or a declaration with a value that cannot be null gives a global the non-null fact, and the statements after it read the global without a test.
// exercises: nullable-reference, narrowing-flow, module-global, top-level-statement
// questions: compiler.md §380 rules 1 to 3, §379 rule 1, §162, collisions.md C17
// tsc: accepts; js-comparable: yes
//
// The statements at the top level of a module are one flow. A store of
// a default after a value that can be null gives the fact, and so does a
// declaration with a value that cannot be null. A later statement reads
// the global without a test. No call runs between the store and the
// read, so no other code can store to the global (C17).

class A {
  x: i32;
  constructor(x: i32) {
    this.x = x;
  }
}

class H {
  a: A | null = null;
}

function find(x: i32): A | null {
  if (x > 0) {
    return new A(x);
  }
  return null;
}

let stored: A | null = find(0);
stored = new A(3);
print(`stored: ${stored.x}`);

let tested: A | null = find(0);
if (tested === null) {
  tested = new A(5);
}
print(`tested: ${tested.x}`);

let declared: A | null = new A(8);
print(`declared: ${declared.x}`);

const fixed: A | null = new A(13);
print(`fixed: ${fixed.x}`);

const holder = new H();
holder.a = new A(21);
print(`holder: ${holder.a.x}`);

let copied: A | null = find(34);
copied = new A(55);
const value: i32 = copied.x;
print(`value: ${value}`);

export function main(): void {
  print(`main: ${declared !== null ? declared.x : -1}`);
}
