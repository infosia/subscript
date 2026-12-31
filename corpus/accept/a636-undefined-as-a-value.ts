// corpus: accept/a636-undefined-as-a-value
// purpose: Absence writes and joins share the nullable reference representation.
// exercises: undefined, assignment, conditional, capture, loop
// questions: compiler.md §450
// tsc: accepts; js-comparable: yes
class A { x: i32 = 7; }
function mk(): A { return new A(); }
function gu(): A | undefined { return undefined; }
function gs(): string | undefined { return "s"; }
function parameter(a?: A): void { a = undefined; print(`${a === undefined}`); }
function array(a?: A[]): void { a = undefined; print(`${a === undefined}`); }
function callback(a?: () => i32): void { a = undefined; print(`${a === undefined}`); }
function choose(k: i32): A | undefined { return k > 0 ? undefined : mk(); }
function optional(a?: A): void { print(`${a === undefined}`); }
function generic<T>(xs?: T[]): void { const ys = xs ?? undefined; print(`${ys === undefined}`); }
export function main(): void {
  print(`${choose(1) === undefined}`);
  optional(1 > 0 ? undefined : mk());
  generic<A>([mk()]);
  let item = gu(); item = mk(); let n: i32 = 0;
  while (item !== undefined) { n += 1; item = n < 2 ? item : undefined; }
  print(`${n}`);
  parameter(mk()); array([mk()]); callback((): i32 => 1);
  let a = gu(); a = mk(); a = undefined; print(`${a === undefined}`);
  const map = new Map<string, A>(); map.set("a", mk());
  let b = map.get("a"); b = undefined; print(`${b === undefined}`);
  let s = gs(); s = undefined; print(`${s === undefined}`);
  let c = gu(); const clear = (): void => { c = undefined; }; clear(); print(`${c === undefined}`);
  let d = gu(); d = mk();
  while (d !== undefined) { print(`${d.x}`); d = undefined; }
  a = b = undefined; print(`${a === undefined} ${b === undefined}`);
  const k: i32 = 1;
  const label = k === 1 ? "one" : undefined; if (label !== undefined) { print(label); } else { print("undefined"); }
  const k2: i32 = 2; const label2 = k2 === 1 ? "one" : undefined; if (label2 !== undefined) { print(label2); } else { print("undefined"); }
  const present = k > 0 ? mk() : undefined; if (present !== undefined) { print(`${present.x}`); }
  const coalesced = choose(0) ?? undefined; if (coalesced !== undefined) { print(`${coalesced.x}`); }
  let str = gs(); const other = gs(); print(`${(str = undefined) === other}`);
  print(`${assignmentReturn() === undefined}`);
  const first = k > 0 ? undefined : gu(); print(`${first === undefined}`);
  const second = k > 0 ? gu() : undefined; print(`${second === undefined}`);
  const fallback = gu() ?? undefined; print(`${fallback === undefined}`);
}

function assignmentReturn(a?: A): A | undefined { return (a = undefined); }
