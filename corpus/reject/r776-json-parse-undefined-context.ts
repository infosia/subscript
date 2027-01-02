// corpus: reject/r776-json-parse-undefined-context
// purpose: Reject JSON.parse with an undefined contextual result.
// exercises: JSON, functions, methods
// questions: compiler.md §458
// tsc: accepts
// expected-error: S012
class P { n: i32 = 1; }
function load(s: string): P | undefined { return JSON.parse(s); }
class Loader { load(s: string): P | undefined { return JSON.parse(s); } }
function strings(s: string): string[] | undefined { return JSON.parse(s); }
export function main(): void {
  const p = load('{"n":7}');
  if (p !== undefined) { print(`${p.n}`); }
  const r = new Loader().load('{"n":8}');
  if (r !== undefined) { print(`${r.n}`); }
  const s = strings('["a"]');
  if (s !== undefined) { print(s[0]); }
}
