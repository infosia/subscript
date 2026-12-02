// corpus: reject/r592-a-call-of-a-getter-that-is-not-a-function
// purpose: Rejects a call of a getter whose type is not a function type. The call does not read the getter as a method with no parameter.
// exercises: accessor, call
// questions: compiler.md §381 rule 3
// tsc: rejects TS6234
// expected-error: S100 at line 19, `g` is a getter of type `i32`, not a method; read it with no call: `.g`, not `.g()`

let reads: i32 = 0;

class H {
  get g(): i32 {
    reads += 1;
    return 4;
  }
}

export function main(): void {
  const h = new H();
  h.g();
  print(`${reads}`);
}
