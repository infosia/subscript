// corpus: accept/a561-a-global-with-no-annotation-reads-the-top-level-flow
// purpose: A global with no annotation reads the facts at its declaration.
// exercises: nullable-reference, narrowing-flow, module-global, generator
// questions: compiler.md §418 rules 1, 2, 4, and 7, §380 rule 1, §156
// tsc: accepts; js-comparable: yes

class A { x: i32 = 1; }
function mk(): A | null { return new A(); }
let gt_store: A | null = mk(); gt_store = new A(); const v_store = gt_store.x;
print(`store: ${v_store}`);
let gt_default: A | null = mk(); if (gt_default === null) { gt_default = new A(); } const v_default = gt_default.x + 1;
print(`default: ${v_default}`);
let gt_copy: A | null = mk(); gt_copy = new A(); const p_copy = gt_copy; const q_copy = p_copy.x;
print(`copy: ${q_copy}`);
class S { static a: A | null = mk(); } S.a = new A(); const v_static = S.a.x;
print(`static: ${v_static}`);
function first(): i32 { let n: i32 = 0; for (const v_generator of gen()) { n += v_generator; } return n; } function* gen() { yield 1; }
print(`generator: ${first()}`);
function readGlobal(): i32 { return p_body.x; } let gt_body: A | null = mk(); gt_body = new A(); const p_body = gt_body;
print(`body: ${readGlobal()}`);
class Node2 { v: i32 = 1; next: Node2 | null = null; } function* walk(root: Node2) { let cur: Node2 | null = root; while (cur !== null) { for (const v of values(cur)) { yield v; } cur = cur.next; } } function* values(n: Node2) { yield n.v; }
for (const v of walk(new Node2())) { print(`${v}`); }
export function main(): void {}
