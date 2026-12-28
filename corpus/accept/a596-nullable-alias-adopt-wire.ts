// corpus: accept/a596-nullable-alias-adopt-wire
// purpose: Check adopted returns and member text (§433).
// exercises: async, generator, nullable
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = CEnum<{x:3;y:7}>;
function show(v: A | null): void { switch(v) { case null: print("null"); break; case "x": print("x"); break; case "y": print("y"); break; } }
async function load(): Promise<A | null> { return "y"; }
async function a(): Promise<A> { return "x"; }
async function member(): Promise<A | null> { return a(); }
async function memberBranch(c:boolean): Promise<A | null> { if(c) return null; return a(); }
async function conditional(c:boolean): Promise<A | null> { return c ? load() : null; }
async function get(): Promise<A | null> { return load(); }
async function nil(): Promise<A | null> { return Promise.resolve(null); }
async function resolved(): Promise<A | null> { return Promise.resolve<A | null>("x"); }
async function branch(c:boolean): Promise<A | null> { if(c) return null; return load(); }
async function id<T>(v:T): Promise<T> { return v; }
async function w<T>(v:T): Promise<T> { return id<T>(v); }
async function cleanup(): Promise<A | null> { try { return load(); } finally { print("finally"); } }
class C { async g(): Promise<A | null> { return "x"; } async f(): Promise<A | null> { return this.g(); } }
function* gen(): Generator<A | null> { yield "x"; yield "y"; yield null; }
export async function main(): Promise<void> {
 show(await member()); show(await memberBranch(true)); show(await memberBranch(false));
 show(await conditional(true)); show(await conditional(false));
 show(await get()); show(await nil()); show(await resolved());
 show(await branch(true)); show(await branch(false));
 const f = async (): Promise<A | null> => load(); show(await f());
 show(await w<A | null>("y")); show(await w<A | null>(null));
 const c = new C(); show(await c.f()); show(await cleanup());
 for (const v of gen()) show(v);
}
