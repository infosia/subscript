// corpus: reject/r751-never-string-addition
// purpose: Two reads of one never-typed place as the operands of +, after a null test as the first operand of &&.
// exercises: null, narrowing, string
// questions: compiler.md §452 rule 3a
// tsc: rejects TS2345
// expected-error: S011
export function main(): void {
  const ns: string[] = ["f"];
  let a: string | null = null;
  ns.forEach((v: string): void => {
    a = v;
  });
  if (a !== null && ns.length > 0) {
    print(a + a);
  }
}
