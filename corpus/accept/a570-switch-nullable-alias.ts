// corpus: accept/a570-switch-nullable-alias
// purpose: A nullable alias selects a switch clause safely.
// exercises: nullable, switch, narrowing, fall-through
// questions: compiler.md §428
// tsc: accepts; js-comparable: yes
// node: matches the expected output.
type A = "x" | "y";
type Wire = CEnum<{ x: 3; y: 0; }>;
class Box { constructor(readonly value: A | null) {} }
function identity(value: A | null): A | null { return value; }
function first(value: A | null): string {
  switch (value) { case null: return "null"; case "x": return value; case "y": return value; }
}
function middle(value: A | null): string {
  switch (value) { case "x": return value; case null: return "null"; default: return value; }
}
function last(value: A | null): string {
  switch (value) { case "x": return value; case "y": return value; case null: return "null"; }
  return "other";
}
function absent(value: A | null): void {
  switch (value) { case "x": print(value); break; case "y": print(value); break; }
  print("after");
}
function fallback(value: A | null): string {
  switch (value) { case "x": return "x"; default: return "default"; }
}
function falls(value: A | null): string {
  switch (value) { case null: case "x": return "fall"; default: return "other"; }
}
export function main(): void {
  print(assigned("y")); print(assigned(null));
  extra(null); extra("x");
  print(first(null)); print(first("x")); print(middle(null)); print(middle("y"));
  print(last(null)); print(last("y")); absent(null); print(fallback(null)); print(falls(null));
  const box: Box = new Box(null); print(first(box.value)); print(first(identity(null)));
  dynamic(null); dynamic("x");
  print(wire(null)); print(wire("x"));
}
function wire(value: Wire | null): string { switch (value) { case null: return "wire-null"; case "x": return value; case "y": return value; } }
function label(): string { print("label"); return "x"; }
function dynamic(value: A | null): void { switch(value) { case label(): print("dynamic"); break; case null: print("dynamic-null"); break; default: break; } }

function extra(value: A | null): void {
  switch(value) { default: print("default-first"); break; case "x": print("member"); break; }
  switch(value) { case label(): print("runtime"); break; default: print("runtime-default"); break; }
  switch(value) { case null: print("null-one"); print("null-two"); case "x": print("fall-many"); break; default: break; }
  for (let i: i32 = 0; i < 2; i++) { switch(value) { case null: continue; default: switch(value) { case "x": print("nested"); break; default: break; } } }
  switch(value) { case null: value = "x"; break; default: value = "y"; break; }
  if (value === null) { return; }
  print(value);
}

function assigned(a: A | null): string { let r: string; switch(a) { case "x": r = "X"; break; case null: r = "N"; break; case "y": r = "Y"; break; } return r; }
