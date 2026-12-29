// corpus: reject/r731-descriptor-alias-equality
// purpose: Rejects presence narrowing through a converted defaulted alias read (§441.1 rule 3a).
// exercises: descriptor, alias, equality
// questions: compiler.md §441
// expected-error: S011
// tsc: rejects TS18048
type Mode = "dark" | "light";
@Descriptor class Opt { mode?: Mode = "dark"; }
export function main(): void {
  const o: Opt = {};
  const m: Map<string, string> = new Map<string, string>(); m.set("mode", "dark");
  const got = m.get("mode");
  if (got !== o.mode) { print("changed"); } else { print(got.toUpperCase()); }
}
