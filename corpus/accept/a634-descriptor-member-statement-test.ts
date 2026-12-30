// corpus: accept/a634-descriptor-member-statement-test
// purpose: A defaulted boolean descriptor member is a statement test.
// exercises: descriptor, logical, statement, for-update
// questions: compiler.md §448, §441
// tsc: accepts; js-comparable: no Q33: The Descriptor decorator has no JavaScript shim.
// Hand-checked: each row calls vd once for true, never for false.
// Each result equals its if control, including the for update.
@Descriptor class D { on?: boolean = true; off?: boolean = false; na?: A | null = null; }
class A { x: i32 = 1; }
let hits: i32 = 0;
function vd(): void { hits++; }
function rows(d: D, k: boolean, a: A | null): void {
 hits = 0; d.on && vd(); print(`${hits}`);
 hits = 0; if (d.on) { vd(); } print(`${hits}`);
 hits = 0; d.on && k && vd(); print(`${hits}`);
 hits = 0; if (d.on && k) { vd(); } print(`${hits}`);
 hits = 0; k && d.on && vd(); print(`${hits}`);
 hits = 0; if (k && d.on) { vd(); } print(`${hits}`);
 hits = 0; a && d.on && vd(); print(`${hits}`);
 hits = 0; if (a && d.on) { vd(); } print(`${hits}`);
 hits = 0; for (let i: i32 = 0; i < 1; d.on && vd()) { i++; } print(`${hits}`);
 hits = 0; for (let i: i32 = 0; i < 1;) { i++; if (d.on) { vd(); } } print(`${hits}`);
 hits = 0; d.on || vd(); print(`${hits}`);
 hits = 0; !d.on && vd(); print(`${hits}`);
}
// §448: each adjacent pair has identical short-circuit behavior.
// Hand-check of added(): rows are OR-chain, AND-left OR, k OR, if,
// not, conditional, AND, OR, OR-left AND, boolean OR-left AND, nullable AND-left OR.
// For ({}, false), each pair prints: 0 1 0 0 1 1 0 1 0 1 1.
// For ({on:false, off:true, na:new A()}, true): 0 1 0 1 0 1 1 0 1 1 0.
// OR calls vd only when all tests are false; AND calls it when all are true.
// The conditional calls vd in either branch; if uses the non-null test.
function added(d: D, k: boolean, requiredOn: boolean, requiredOff: boolean, a: A | null): void {
 hits = 0; d.on || d.off || vd(); print(`${hits}`);
 hits = 0; requiredOn || requiredOff || vd(); print(`${hits}`);
 hits = 0; (d.on && k) || vd(); print(`${hits}`);
 hits = 0; (requiredOn && k) || vd(); print(`${hits}`);
 hits = 0; k || d.on || vd(); print(`${hits}`);
 hits = 0; k || requiredOn || vd(); print(`${hits}`);
 hits = 0; if (d.na) { vd(); } print(`${hits}`);
 hits = 0; if (a !== null) { vd(); } print(`${hits}`);
 hits = 0; !d.na && vd(); print(`${hits}`);
 hits = 0; !(a !== null) && vd(); print(`${hits}`);
 hits = 0; d.na ? vd() : vd(); print(`${hits}`);
 hits = 0; a !== null ? vd() : vd(); print(`${hits}`);
 hits = 0; d.na && vd(); print(`${hits}`);
 hits = 0; (a !== null) && vd(); print(`${hits}`);
 hits = 0; d.na || vd(); print(`${hits}`);
 hits = 0; (a !== null) || vd(); print(`${hits}`);
 hits = 0; (d.na || k) && vd(); print(`${hits}`);
 hits = 0; ((a !== null) || k) && vd(); print(`${hits}`);
 hits = 0; (d.on || k) && vd(); print(`${hits}`);
 hits = 0; (requiredOn || k) && vd(); print(`${hits}`);
 hits = 0; (d.na && k) || vd(); print(`${hits}`);
 hits = 0; ((a !== null) && k) || vd(); print(`${hits}`);
}
export function main(): void {
 rows({}, true, new A());
 rows({ on: false }, true, new A());
 rows({}, false, null);
 added({}, false, true, false, null);
 added({ on: false, off: true, na: new A() }, true, false, true, new A());
}
