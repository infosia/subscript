// corpus: accept/a564-free-closure-regex
// purpose: Releases function environments and regex values, then continues each case.
// exercises: Context.free, closures, RegExp, manual-free
// questions: Q6, compiler.md §423
// tsc: accepts; js-comparable: no Q6: The Context memory API has no JavaScript shim.
function mk(n: i32): () => i32 { return (): i32 => n + 1; }
function top(): i32 { return 10; }
class Holder { f: () => i32 = top; }
async function counted(): Promise<i32> { return 4; }
function capture(p: Promise<i32>): () => i32 { return (): i32 => { const copy = p; return 4; }; }
export async function main(): Promise<void> {
  const f = mk(1); print(`${f()}`); Context.free(f); print("after 1");
  const h = new Holder(); h.f = mk(2); print(`${h.f()}`); Context.free(h.f); print("after 2");
  const n: i32 = 3;
  const a = async (): Promise<i32> => n;
  print(`${await a()}`); Context.free(a); print("after 3");
  const p = counted(); await p;
  const c = capture(p); print(`${c()}`); Context.free(c); print("after 4");
  const q = (): i32 => 9; print(`${q()}`); Context.free(q); print("after 5");
  const k: i32 = 6; const local = (): i32 => k;
  print(`${local()}`); Context.free(local); print("after 6");
  const t: () => i32 = top; print(`${t()}`); Context.free(t); print("after 7");
  const r = new RegExp("x", "g"); print(`${r.test("x")}`); Context.free(r); print("after 8");
  const s = new RegExp("x", "g"); const source = s.source; const flags = s.flags;
  print(`${source} ${flags}`); Context.free(s); print(`${source} ${flags} after 9`);
  const lit = /y/; const again = lit; print(`${lit.test("y")}`); Context.free(lit); print(`${again.test("y")} after 10`);
}
