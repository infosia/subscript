// corpus: reject/r621-cursor-null-this-field-loop
// purpose: A field cursor keeps its null fact at the loop head.
// exercises: narrowing, nullable-reference
// questions: compiler.md §398 rule 3a
// tsc: rejects TS2339; js-comparable: no
// expected-error: S011 at line 8
class N { v: i32 = 1; next: N | null = null; }
class W { cur: N | null = null; fill(): void { this.cur = new N(); } walk(): void { this.cur = null; this.fill(); while (this.cur !== null) { print(`${this.cur.v}`); this.cur = this.cur.next; } } }
