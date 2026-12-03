// corpus: accept/a538-an-array-of-handles-that-the-program-drops
// purpose: An array holds the await of each handle that it contains.
// exercises: async-function, array-literal, array-push, array-map, return, promise-all
// questions: compiler.md §388 rules 1 to 5
// tsc: accepts; js-comparable: yes
//
// Each job prints its argument once. The final awaits give each task time to end.

async function job(n: i32): Promise<i32> {
  print(`${n}`);
  return n;
}

function pushed(): Promise<i32>[] {
  const hs: Promise<i32>[] = [];
  hs.push(job(4));
  return hs;
}

function literal(): Promise<i32>[] {
  return [job(7)];
}

export async function main(): Promise<void> {
  const pushedHere: Promise<i32>[] = [];
  pushedHere.push(job(1));
  const mapped = [2].map(job);
  const dropped: Promise<i32>[] = [job(3)];
  pushed();
  const held: Promise<i32>[] = [job(5), job(6)];
  print((await Promise.all(held)).join(","));
  print((await Promise.all(literal())).join(","));
}
