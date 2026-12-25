// corpus: reject/r658-nullish-default-is-an-absent-parameter
// purpose: compiler.md §412.2: the fallback of `??` is not an optional parameter with no presence fact.
// exercises: optional-parameter, absence
// questions: compiler.md §412.2
// tsc: accepts
// expected-error: S100 at line 7
function f(size?: u64, d?: u64): string { const a = size ?? d; return `${a}`; }
export function main(): void { print(f(1)); }
// alternative: function f(size?: u64, d?: u64): string { if (d !== undefined) { const a = size ?? d; return `${a}`; } return "n"; }
