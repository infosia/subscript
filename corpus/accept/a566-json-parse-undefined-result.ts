// corpus: accept/a566-json-parse-undefined-result
// purpose: JSON.parse preserves undefined function results and optional parameters.
// exercises: JSON, functions, methods
// questions: Q9
// tsc: accepts; js-comparable: yes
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
