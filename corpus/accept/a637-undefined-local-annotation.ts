// corpus: accept/a637-undefined-local-annotation
// purpose: Written nullable undefined locals use the existing reference representation.
// exercises: undefined, annotation, capture, generic, loop
// questions: compiler.md §451
// js-comparable: yes
// tsc: accepts
class A { x: i32 = 7; }
function mk(): A { return new A(); }
function gu(): A | undefined { return undefined; }
function gv(): A | undefined { return mk(); }
class Holder<T> {
  use(value: T): boolean { let a: T | undefined = value; a = undefined; return a === undefined; }
}
class Box { v: i32 = 1; }
function pick(): Box | undefined { return undefined; }
export function main(): void {
  let a: A | undefined = gv();
  const fromValue: A | undefined = gv();
  const b: A | undefined = gu();
  const map = new Map<string, A>();
  const hit: A | undefined = map.get("k");
  let mutableHit: A | undefined = map.get("k");
  const xs: A[] = [mk()];
  const found: A | undefined = xs.find((v: A): boolean => v.x === 7);
  let mutableFound: A | undefined = xs.find((v: A): boolean => v.x === 7);
  let present: A | undefined = mk();
  print(`${present.x}`);
  let token: A | undefined = undefined;
  let empty: A | undefined;
  print(`${empty === undefined}`);
  for (let i: i32 = 0; i < 1; i += 1) { empty = mk(); }
  if (empty !== undefined) { print(`${empty.x}`); }
  let captured: A | undefined;
  xs.forEach((v: A): void => { captured = v; });
  if (captured !== undefined) { print(`${captured.x}`); }
  let s: string | undefined = "hello"; s = undefined;
  let arr: A[] | undefined = xs; arr = undefined;
  let m: Map<string, A> | undefined = map; m = undefined;
  let fn: (() => i32) | undefined = (): i32 => 7; fn = undefined;
  const write = (): void => { a = mk(); };
  write(); a = undefined;
  for (let local: A | undefined = gv(); local !== undefined; local = undefined) { print(`${local.x}`); }
  const box = new Holder<A>();
  print(`${box.use(mk())}`);
  print(`${b === undefined}`); print(`${hit === undefined}`); print(`${found !== undefined}`);
  print(`${s === undefined}`); print(`${arr === undefined}`); print(`${m === undefined}`); print(`${fn === undefined}`);
  { const b: Box | undefined = pick(); print(`${b === undefined}`); }
}
