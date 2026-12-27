// corpus: reject/r663-json-undefined-call
// purpose: Reports undefined JSON arguments at each caller.
// exercises: JSON.stringify, undefined
// questions: none
// tsc: accepts
// expected-error: S012 at each JSON call
class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
export function main(): void {
  const m = new Map<string, P>();
  print(JSON.stringify(find(true)));
  print(JSON.stringify(m.get("a")));
}
