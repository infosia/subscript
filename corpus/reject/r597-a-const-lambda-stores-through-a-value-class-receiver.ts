// corpus: reject/r597-a-const-lambda-stores-through-a-value-class-receiver
// purpose: A lambda that leaves its call cannot capture a value class receiver.
// exercises: lambda, capture, value-class, this
// questions: compiler.md §385 rule 2, collisions.md C24
// tsc: accepts
// expected-error: S100 at line 9, a lambda cannot capture a ValueType receiver; the capture is a copy; use a lambda written directly as the callback of a built-in such as `forEach`

@ValueType
class V { n: i32 = 0; f(): void { const g = (): void => { this.n += 1; }; keep(g); } }
export function main(): void {}

function keep<T>(cb: T): T { return cb; }
