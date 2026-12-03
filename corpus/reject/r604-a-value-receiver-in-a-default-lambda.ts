// corpus: reject/r604-a-value-receiver-in-a-default-lambda
// purpose: A default lambda cannot keep a value receiver address.
// exercises: this, lambda, capture, default
// questions: compiler.md §390 rule 3
// tsc: accepts
// expected-error: S009 at line 10, a lambda in a parameter default cannot capture `this`
@ValueType
class V {
  n: i32 = 3;
  run(f: () => i32 = (): i32 => this.n): i32 { return f(); }
}
export function main(): void {}
