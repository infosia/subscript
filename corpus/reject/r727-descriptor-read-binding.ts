// corpus: reject/r727-descriptor-read-binding
// purpose: Rejects a binding pattern that reads defaulted members (§441.1).
// exercises: descriptor, operand-permit
// questions: compiler.md §441
// expected-error: S100
// tsc: rejects TS18048
@Descriptor class Opt { w?: i32 = 640; h?: i32 = 480; }
function area({ w, h }: Opt): i32 { return w * h; }
export function main(): void { print(`${area({})}`); }
