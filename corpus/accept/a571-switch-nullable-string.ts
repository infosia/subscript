// corpus: accept/a571-switch-nullable-string
// purpose: A nullable string selects a switch clause safely.
// exercises: nullable, switch, narrowing, fall-through
// questions: compiler.md §428
// tsc: accepts; js-comparable: yes
// node: matches the expected output.
class Box { constructor(readonly value: string | null) {} }
function identity(value: string | null): string | null { return value; }
function first(value: string | null): string {
  switch (value) { case null: return "null"; case "x": return value; case "y": return value; }
  return "other";
}
function middle(value: string | null): string {
  switch (value) { case "x": return value; case null: return "null"; default: return value; }
}
function last(value: string | null): string {
  switch (value) { case "x": return value; case "y": return value; case null: return "null"; }
  return "other";
}
function absent(value: string | null): void {
  switch (value) { case "x": print(value); break; case "y": print(value); break; }
  print("after");
}
function fallback(value: string | null): string {
  switch (value) { case "x": return "x"; default: return "default"; }
}
function falls(value: string | null): string {
  switch (value) { case null: case "x": return "fall"; default: return "other"; }
}
export function main(): void {
  empty(null); empty("");
  extra(null); extra("x");
  print(first(null)); print(first("x")); print(middle(null)); print(middle("y"));
  print(last(null)); print(last("y")); absent(null); print(fallback(null)); print(falls(null));
  const box: Box = new Box(null); print(first(box.value)); print(first(identity(null)));
  print(effects(null));
  const prefix: string = "x"; print(middle(prefix + "y"));
}
function label(): string { print("label"); return "x"; }
function effects(value: string | null): string { switch(value) { case label(): return "x"; case null: return "null"; default: return "other"; } }

function extra(value: string | null): void {
  switch(value) { default: print("default-first"); break; case "x": print("member"); break; }
  switch(value) { case label(): print("runtime"); break; default: print("runtime-default"); break; }
  switch(value) { case null: print("null-one"); print("null-two"); case "x": print("fall-many"); break; default: break; }
  for (let i: i32 = 0; i < 2; i++) { switch(value) { case null: continue; default: switch(value) { case "x": print("nested"); break; default: break; } } }
  switch(value) { case null: value = "x"; break; default: value = "y"; break; }
  if (value === null) { return; }
  print(value);
}

function empty(value: string | null): void { switch(value) { case "": print("empty"); break; default: print("not-empty"); } }
