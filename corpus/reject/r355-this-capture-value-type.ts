// corpus: reject/r355-this-capture-value-type
// purpose: Rejects a copy of a ValueType receiver.
// exercises: this, lambda, capture
// questions: C2, C24, compiler.md §157
// tsc: accepts
// expected-error: S100 at line 8, a lambda cannot capture a ValueType receiver; the capture is a copy; use a lambda written directly as the callback of a built-in such as `forEach`

@ValueType class C { n: i32 = 1; read(): i32 { const cb = (): i32 => this.n; keep(cb); return cb(); } }
export function main(): void {}

function keep<T>(cb: T): T { return cb; }
