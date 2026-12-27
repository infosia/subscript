// corpus: accept/a565-json-shared-helper-callers
// purpose: Shares JSON helpers across callers and a repeated loop check.
// exercises: JSON, functions, methods, lambda, async, generator, loop rollback
// questions: Q9
// tsc: accepts; js-comparable: no C6: The parse failure messages are this project's.
class P { n: i32 = 1; }
type Alias = P;
function free(v: P): void { print(JSON.stringify(v)); print(`${JSON.parse<P>('{"n":2}').n}`); }
class Caller {
  run(v: P): void { print(JSON.stringify(v)); print(`${JSON.parse<P>('{"n":3}').n}`); }
}
async function task(v: P): Promise<void> { print(JSON.stringify(v)); print(`${JSON.parse<P>('{"n":5}').n}`); }
function* values(v: P): Generator<i32> {
  print(JSON.stringify(v)); yield JSON.parse<P>('{"n":6}').n;
}
function loop(a: P | null, next: P | null): void {
  if (a !== null) {
    let rounds: i32 = 0;
    while (true) {
      if (rounds === 1) { break; }
      rounds += 1;
      const p = JSON.parse<P>('{"n":7}');
      print(JSON.stringify(p));
      a = next;
      if (a !== null) { print(`${a.n}`); }
      continue;
    }
  }
  const p = JSON.parse<P>('{"n":8}');
  print(JSON.stringify(p));
}
export async function main(): Promise<void> {
  const v = new P(); free(v); new Caller().run(v);
  const f = (): void => { print(JSON.stringify(v)); print(`${JSON.parse<P>('{"n":4}').n}`); };
  f(); await task(v);
  for (const n of values(v)) { print(`${n}`); }
  try { JSON.parse<P>('{"n":"bad"}'); }
  catch (e) { if (e instanceof TypeError) { print(e.message); } }
  try { JSON.parse<Alias>('{"n":"bad"}'); }
  catch (e) { if (e instanceof TypeError) { print(e.message); } }
  loop(v, null);
}
