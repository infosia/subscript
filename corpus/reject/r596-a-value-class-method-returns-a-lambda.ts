// corpus: reject/r596-a-value-class-method-returns-a-lambda
// purpose: A lambda that leaves its call cannot capture a value class receiver.
// exercises: lambda, capture, value-class, this
// questions: compiler.md §385 rule 2, collisions.md C24
// tsc: accepts
// expected-error: S100 at line 9, a lambda cannot capture a ValueType receiver; the capture is a copy; use a lambda written directly as the callback of a built-in such as `forEach`

@ValueType
class V { n: i32 = 0; f(): () => i32 { return (): i32 => this.n; } }
export function main(): void {}
