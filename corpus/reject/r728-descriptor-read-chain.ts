// corpus: reject/r728-descriptor-read-chain
// purpose: Rejects a defaulted member consumed by a later chain link (§441.1).
// exercises: descriptor, operand-permit
// questions: compiler.md §441
// expected-error: S100
// tsc: rejects TS18048
@Descriptor class W { t?: string = "win"; }
function title(w: W | null): i32 { return w?.t.length ?? 0; }
export function main(): void { print(`${title({})}`); }
