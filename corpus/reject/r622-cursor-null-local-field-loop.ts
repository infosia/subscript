// corpus: reject/r622-cursor-null-local-field-loop
// purpose: A field cursor keeps its null fact at the loop head.
// exercises: narrowing, nullable-reference
// questions: compiler.md §398 rule 3a
// tsc: rejects TS2339; js-comparable: no
// expected-error: S011 at line 8
class N { v: i32 = 1; next: N | null = null; }
export function main(): void { const l = new L(); l.cur = null; while (l.cur !== null) { print(`${l.cur.v}`); l.cur = l.cur.next; } } class L { cur: N | null = null; }
