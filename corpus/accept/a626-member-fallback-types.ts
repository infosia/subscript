// corpus: accept/a626-member-fallback-types
// purpose: Tests nullish result types for absent and present descriptor aliases.
// exercises: string fallback, null fallback, nullable alias fallback, optional chain, presence fact
// questions: Q33, Q32
// tsc: accepts; js-comparable: no Q33: The Descriptor decorator has no JavaScript shim.
type A = "x" | "y";
@Descriptor class C { name?: A; }
function nullable(a: A | null): void { if (a === null) { print("null"); } else { print(a); } }
function show(q: C | null, a: A | null, s: string): void {
 print(q?.name ?? "default");
 nullable(q?.name ?? null);
 nullable(q?.name ?? a);
 print(q?.name ?? s);
 if (q !== null && q.name !== undefined) { print(q?.name.toUpperCase() ?? "none"); }
}
function direct(o: C, a: A | null, s: string): void {
 print(o.name ?? "default");
 nullable(o.name ?? null);
 nullable(o.name ?? a);
 print(o.name ?? s);
}
export function main(): void {
 show(null, "y", "text");
 show({}, null, "text");
 show({ name: "x" }, "y", "text");
 direct({}, "y", "text");
 direct({}, null, "text");
 direct({ name: "x" }, null, "text");
}
