// corpus: reject/r659-reference-optional-parameter-read-without-the-fact
// purpose: compiler.md §415 rule 2: a template read of an optional reference parameter needs the presence fact.
// exercises: optional-parameter, presence, template
// questions: compiler.md §415 rule 2
// tsc: accepts
// expected-error: S100 at line 7
function label(v?: string): string { return `${v}`; }
export function main(): void { print(label()); }
