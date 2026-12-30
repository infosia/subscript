// corpus: accept/a632-capture-and-declaration-one-name
// purpose: A parameter or body declaration hides a capture.
// exercises: lambda, capture, default, async, group
// questions: compiler.md §445
// tsc: accepts; js-comparable: yes
function row0(): void { const n = 3; const show = (): i32 => twice(n); const twice = (n: i32): i32 => n * 2; print(`${show()}`); }

function row1(): void { const n = 3; const show = (): i32 => twice(n); const twice = (x: i32): i32 => { const n = x * 2; return n; }; print(`${show()}`); }

function row2(): void { const k = 7; const L = (x: i32, y: i32 = k): i32 => { const k = 50; return x + y + k; }; print(`${L(1)}`); }

function row3(): void { const k = 7; const L = (x: i32, y = k): i32 => { const k = 50; return x + y + k; }; print(`${L(1)} ${L(1, 2)}`); }

function row4(): void { const k = 7; const A = (): i32 => { const k = 1000; return L(1) + k; }; const L = (x: i32, d: i32 = k): i32 => x + d; print(`${A()}`); }

function row5(): void { const k = 7; const A = (): i32 => { const k = 1000; return L(1) + k; }; const L = (x: i32): i32 => x + k; print(`${A()}`); }

function row6(): void { const n = 3; const m = 10; const a = (): i32 => b(n) + m; const b = (m: i32): i32 => c(m) + n; const c = (n: i32): i32 => n * 2; print(`${a()}`); }

async function w(n: i32): Promise<i32> { return n; } async function row7(): Promise<void> { const n = 3; const show = async (): Promise<i32> => await twice(n); const twice = async (n: i32): Promise<i32> => (await w(n)) * 2; print(`${await show()}`); }

function row8(): void { const n = 3; const show = (): i32 => [1, 2].map(twice)[0] + n; const twice = (n: i32): i32 => n * 2; print(`${show()}`); }

export async function main(): Promise<void> { row0(); row1(); row2(); row3(); row4(); row5(); row6(); await row7(); row8(); }
