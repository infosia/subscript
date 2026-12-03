// corpus: accept/a545-a-called-lambda-passed-to-a-callback-built-in
// purpose: Named callback writers change the outer binding.
// exercises: lambda, capture, array
// questions: compiler.md §399 rules 1 to 5
// tsc: accepts; js-comparable: yes
class Box { x: i32; constructor(x: i32) { this.x = x; } }
export function main(): void {
  const xs: i32[] = [1, 2, 3];
  let n: i32 = 0;
  const bump = (x: i32): void => { n += x; };
  xs.forEach(bump); print(`forEach ${n}`);
  const add = (x: i32): i32 => { n += x; return x * 2; };
  const mapped = xs.map(add); print(`map ${n} ${mapped.join(",")}`);
  const keep = (x: i32): boolean => { n++; return x > 1; };
  const kept = xs.filter(keep); print(`filter ${n} ${kept.join(",")}`);
  const test = (x: i32): boolean => { n++; return x === 2; };
  print(`some ${xs.some(test)} ${n}`);
  const boxes: Box[] = [new Box(1), new Box(2), new Box(3)];
  const match = (b: Box): boolean => { n++; return b.x === 2; };
  const found = boxes.find(match);
  if (found !== undefined) { print(`find ${found.x} ${n}`); }
  const sum = (a: i32, x: i32): i32 => { n += x; return a + x; };
  print(`reduce ${xs.reduce(sum, 0)} ${n}`);
  const compare = (a: i32, b: i32): i32 => { n = a + b; return a - b; };
  const pair: i32[] = [2, 1]; pair.sort(compare); print(`sort ${pair.join(",")} ${n}`);
  for (let i: i32 = 0; i < 2; i++) { xs.forEach(bump); }
  print(`loop ${n}`);
}
