// corpus: accept/a524-narrowing-of-a-captured-binding
// purpose: A lambda body keeps the null test of a parameter or a `let` that it captures by value.
// exercises: narrowing, capture, parameter-capture, async-arrow, lambda
// questions: compiler.md §372 rules 1 and 3, collisions.md C7
// tsc: accepts; js-comparable: yes
//
// Each lambda below captures a parameter or a `let` local that no
// assignment names. A null test before the lambda narrows the binding,
// and the lambda body keeps that fact, as for a `const` local.

class A {
  x: i32 = 1;
}

function bang(x: string | null): string {
  if (x !== null) {
    const g = (): string => x + "!";
    return g();
  }
  return "none";
}

function ask(x: string | null): string {
  if (x === null) {
    return "none";
  }
  const g = (): string => x + "?";
  return g();
}

function prefixed(xs: string[], pre: string | null): string[] {
  if (pre === null) {
    return xs;
  }
  return xs.map((s: string): string => pre + s);
}

function copied(x: string | null): string {
  let y = x;
  if (y !== null) {
    const g = (): string => y + "!";
    return g();
  }
  return "none";
}

function declared(): i32 {
  let a: A | null = new A();
  const g = (): i32 => a.x;
  return g();
}

async function later(a: A | null): Promise<i32> {
  if (a === null) {
    return 0;
  }
  const g = async (): Promise<i32> => a.x + 10;
  return await g();
}

function nested(a: A | null): i32 {
  if (a === null) {
    return 0;
  }
  const g = (): i32 => {
    const h = (): i32 => a.x + 20;
    return h();
  };
  return g();
}

export async function main(): Promise<void> {
  print(`${bang("a")} ${bang(null)}`);
  print(`${ask("b")} ${ask(null)}`);
  print(prefixed(["p", "q"], "-").join(","));
  print(prefixed(["p", "q"], null).join(","));
  print(`${copied("c")} ${copied(null)}`);
  print(`${declared()}`);
  print(`${await later(new A())} ${await later(null)}`);
  print(`${nested(new A())} ${nested(null)}`);
}
