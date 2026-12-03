// corpus: accept/a539-a-default-lambda-that-reads-this
// purpose: A default lambda holds its reference receiver.
// exercises: this, lambda, capture, default
// questions: compiler.md §390 rules 1 to 5
// tsc: accepts; js-comparable: yes
class H {
  n: i32 = 3;
  constructor(f: () => i32 = (): i32 => this.n) { print(`ctor ${f()}`); }
  run(f: () => i32 = (): i32 => this.n): i32 { return f(); }
  keep(f: () => i32 = (): i32 => this.n): () => i32 { return f; }
  each(xs: i32[], f: (x: i32) => void = (x: i32): void => { this.n += x; }): void { xs.forEach(f); }
  async later(f: () => i32 = (): i32 => this.n): Promise<i32> {
    await Context.suspend();
    return f();
  }
}
function make(): () => i32 { const h = new H(); h.n = 42; return h.keep(); }
export async function main(): Promise<void> {
  const h = new H();
  print(`run ${h.run()} ${h.run((): i32 => 9)}`);
  print(`keep ${h.keep()()} ${h.keep((): i32 => 8)()}`);
  h.each([1, 2]);
  h.each([7], (x: i32): void => { print(`arg ${x}`); });
  print(`each ${h.n}`);
  print(`later ${await h.later()} ${await h.later((): i32 => 11)}`);
  const f = make();
  Context.collect();
  print(`held ${f()}`);
}
