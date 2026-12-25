// corpus: accept/a558-a-lambda-stores-to-a-boolean-local
// purpose: compiler.md §413: captured boolean storage has its pointee type.
// exercises: boolean, lambda, optional parameter, forEach
// questions: compiler.md §413 rule 1
// tsc: accepts; js-comparable: yes
function b3(start: boolean): string {
  let dirty = start;
  let n: i32 = 0;
  const touch = (): void => { n += 1; dirty = true; };
  touch();
  if (dirty) { return `dirty ${n}`; }
  return "clean";
}
function parameter(flag: boolean): boolean {
  const f = (): void => { flag = true; }; f(); return flag;
}
function toggle(): boolean {
  let flag = false;
  const f = (): void => { flag = !flag; };
  for (let i = 0; i < 5; i += 1) f();
  return flag;
}
function callback(): boolean {
  let flag = false;
  [1, 2].forEach((): void => { flag = true; });
  return flag;
}
function coalesce(x?: u64): u64 { const f = (): void => { x = 5; }; f(); return x ?? 6; }
function assign(x?: u64): u64 { const f = (): void => { x = 5; }; f(); x ??= 6; return x; }
function presence(x?: u64): u64 { const f = (): void => { x = 5; }; f(); return x === undefined ? 0 : x; }
export function main(): void {
  print(b3(false)); print(b3(true));
  print(`${parameter(false)}`); print(`${toggle()}`); print(`${callback()}`);
  print(`${coalesce()} ${coalesce(0)}`);
  print(`${assign()} ${assign(0)}`);
  print(`${presence()} ${presence(0)}`);
}
