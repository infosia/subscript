// corpus: reject/r593-a-return-of-a-field-with-the-wrong-result-type
// purpose: TypeScript reads a field as `null` after a store of `null`, and a method call that fills the field does not change that.
// exercises: nullable-reference, narrowing-flow, class-field, method
// questions: compiler.md §383 rule 2, collisions.md C7
// tsc: accepts
// expected-error: S011 at line 23, TypeScript keeps the null fact for `this.a` from the store at line 20. Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared field or binding stores, and direct returns accept the narrowed place. Write `null as T | null` in that store.

class A {
  x: i32 = 1;
}

class Holder {
  a: A | null = null;

  fill(): void {
    this.a = new A();
  }

  read(): string {
    this.a = null;
    this.fill();
    if (this.a !== null) {
      return this.a;
    }
    return "";
  }
}

export function main(): void {
  print(`${new Holder().read()}`);
}
