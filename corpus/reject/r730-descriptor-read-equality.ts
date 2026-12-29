// corpus: reject/r730-descriptor-read-equality
// purpose: Rejects presence narrowing from equality with a defaulted member (§441.1 rule 3a).
// exercises: descriptor, operand-permit
// questions: compiler.md §441
// expected-error: S011
// tsc: rejects TS18048
@Descriptor class C { v?: string = "dv"; }
export function main(): void { const a: C = {}; const m: Map<string, string> = new Map<string, string>(); m.set("mode", "dv");
const got = m.get("mode");
if (got !== a.v) { print("changed"); } else { print(got.toUpperCase()); } }
