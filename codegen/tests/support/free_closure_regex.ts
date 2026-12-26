const pattern = "x";
const flags = "";
function mk(n: i32): () => i32 { return (): i32 => n; }
async function value(): Promise<i32> { return 7; }
const promise = value();
function capture(p: Promise<i32>): () => i32 { return (): i32 => { const copy = p; return 7; }; }
function top(): i32 { return 9; }
export function form0(): void { const f = mk(1); Context.free(f); }
export function form1(): void { const f = mk(1); }
export function form2(): void { const r = new RegExp(pattern, flags); r.test(pattern); Context.free(r); }
export function form3(): void { const r = new RegExp(pattern, flags); r.test(pattern); }
export function form4(): void { const f = capture(promise); Context.free(f); }
export function form5(): void { const f = capture(promise); }
export function form6(): void {
  const n: i32 = 4;
  const f = (): i32 => n;
  Context.free(f); Context.free(f);
  const empty = (): i32 => 3;
  Context.free(empty); Context.free(empty);
  Context.free(top); Context.free(top);
  const literal = /x/;
  Context.free(literal); Context.free(literal);
}
export function main(): void {}
export function churn(): void { for (let i: i32 = 0; i < 1000; i += 1) { const f = mk(i); Context.free(f); } }
export function control(): void { for (let i: i32 = 0; i < 1000; i += 1) { const f = mk(i); } }
