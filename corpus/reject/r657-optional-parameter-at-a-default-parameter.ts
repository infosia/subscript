// corpus: reject/r657-optional-parameter-at-a-default-parameter
// purpose: compiler.md §412.2: an optional parameter with no presence fact is not an argument at a parameter with a default.
// exercises: optional-parameter, absence
// questions: compiler.md §412.2
// tsc: accepts
// expected-error: S100 at line 8
function g(size: u64 = 5): string { return `${size}`; }
function f(size?: u64): string { return g(size); }
export function main(): void { print(f(1)); }
// alternative: function f(size?: u64): string { return size !== undefined ? g(size) : g(); }
