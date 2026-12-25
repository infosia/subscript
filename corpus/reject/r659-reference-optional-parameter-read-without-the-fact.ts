// corpus: reject/r659-reference-optional-parameter-read-without-the-fact
// purpose: compiler.md §416 rule 9: a template read needs a non-null value.
// exercises: optional-parameter, presence, template
// questions: compiler.md §416 rule 9
// tsc: accepts
// expected-error: S100, narrow with `!== undefined` first
function label(v?: string): string { return `${v}`; }
export function main(): void { print(label()); }
