// corpus: accept/a598-spread-position
// purpose: Read spread elements before later writes (§434).
// exercises: array-spread, evaluation-order
// questions: compiler.md §434
// tsc: accepts; js-comparable: yes
class C { n: i32 = 0; constructor(n: i32) { this.n = n; } }
function tag(s: string, v: i32): i32 { print(s); return v; }
function mk(s: string): i32[] { print(s); return [7]; }
@ValueType
class Value { n:i32; constructor(n:i32){this.n=n;} }
class ConstructorWriter { n:i32=1; constructor(xs:ConstructorWriter[]){xs.push(this);} }
class Writer { xs: i32[]; constructor(xs:i32[]) { this.xs=xs; xs.push(8); } get value():i32 { this.xs.push(7); return 3; } }
function asResult(xs:i32[], f:()=>i32):i32[] { return [...xs,f()]; }
function show(xs:i32[]):void { print(xs.join(",")); }
class SpreadItem { n: i32; constructor(n: i32) { this.n = n; } }
function* spreadWrite(values: i32[]): Generator<i32> { values.push(9); yield 2; }
export function main(): void {
  const n: i32[] = [1];
  const f = (): i32 => { n.push(9); return 2; };
  const r = [...n, f(), ...n];
  print(`a ${r.join(",")}`);
  const m: i32[] = [1, 2];
  const g = (): i32 => { m[0] = 50; return 3; };
  const r2 = [...m, g()];
  print(`b ${r2.join(",")}`);
  const r3 = [tag("t1", 1), ...mk("m1"), tag("t2", 2), ...mk("m2")];
  print(`c ${r3.join(",")}`);
  const k: i32[] = [1, 2, 3];
  const h = (): i32 => { k.pop(); k.pop(); return 4; };
  const r4 = [...k, h()];
  print(`d ${r4.join(",")}`);
  const cs: C[] = [new C(1)];
  const cf = (): C => { cs.push(new C(2)); return new C(3); };
  const r5 = [...cs, cf(), ...cs];
  for (const c of r5) print(`e ${c.n}`);
  const s: string[] = ["a"];
  const sf = (): string => { s.push("z"); return "b"; };
  const r6 = [...s, sf(), ...s];
  print(`f ${r6.join(",")}`);
  const a2 = Array.from(n);
  n.push(100);
  print(`g ${a2.length}`);
  const q: i32[] = [1];
  const qf = (): i32[] => { q.push(5); return q; };
  const r7 = [...q, ...qf()];
  print(`h ${r7.join(",")}`);
  const nullable: (string | null)[] = ["a",null];
  const nf=():string=>{nullable.push("z");return "b";};
  for(const value of [...nullable,nf(),...nullable]) print(value === null ? "null" : value);
  const nulls:null[]=[null];
  const nc=():C=>{nulls.push(null);return new C(2);};
  const converted:(C|null)[]=[...nulls,nc(),...nulls];
  print(`${converted.length}`);
  const funcs:(()=>i32)[]=[()=>1];
  const fun=():()=>i32=>{funcs.push(()=>9);return ()=>2;};
  for(const fn of [...funcs,fun(),...funcs]) print(`${fn()}`);
  const z:i32[]=[1];
  const writer=new Writer(z);
  show([...z,writer.value]);
  const mutate=():i32=>{z.push(6);return 4;};
  show([...z,...[mutate()]]);
  show([...z,mutate()]);
  show(asResult(z,mutate));
  show(Array.from([...z,mutate()]));
  const constructed:Writer[]=[writer];
  print(`${[...constructed,new Writer(z)].length}`);
  const vs:Value[]=[new Value(1)];
  const vf=():Value|null=>{vs.push(new Value(9));return null;};
  const boxed:(Value|null)[]=[...vs,vf(),...vs];
  for(const value of boxed) print(value === null ? "null" : `${value.n}`);
  const constructorSource:ConstructorWriter[]=[];
  const first=new ConstructorWriter(constructorSource);
  print(`${[...constructorSource,new ConstructorWriter(constructorSource)].length}`);
  const setSource=new Set<i32>();setSource.add(1);
  const setWriter=():i32=>{setSource.add(9);return 2;};
  show([...setSource,setWriter(),...setSource]);
  const stringWriter=():string=>"b";
  print([..."a",stringWriter()].join(","));
  const fx: FixedArray<i32, 2> = [1, 2];
  const ff = (): i32 => { fx[0] = 9; return 0; };
  const r8 = [...fx, ff()];
  print(`i ${r8.join(",")}`);
  const nullSource: null[] = [null];
  const nullLater = (): SpreadItem => new SpreadItem(7);
  const nullConverted: (SpreadItem | null)[] = [...nullSource, nullLater()];
  for (const v of nullConverted) print(v === null ? "null" : `${v.n}`);
  const stepSource: i32[] = [1];
  const writeStepper = spreadWrite(stepSource);
  const writeStep = (): i32 => { writeStepper.next(); return 2; };
  print([...stepSource, writeStep(), ...stepSource].join(","));
}
