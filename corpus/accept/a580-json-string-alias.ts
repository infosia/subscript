// corpus: accept/a580-json-string-alias
// purpose: Check JSON string-literal aliases in each legal position (§432).
// exercises: JSON, string-alias, nullable, CEnum, ValueType
// questions: compiler.md §432
// tsc: accepts; js-comparable: yes
// pin: S014 (Red). Node matches the golden.
type A = "x" | "y" | 'quote"' | 'back\\slash' | "日本";
type W = CEnum<{ low: 3; high: 0; }>;
@ValueType
class V { a: A = "x"; w: W = "low"; }
class D { a: A = "y"; b: A | null = null; xs: A[] = ["x", "y"]; v: V = new V(); w: W = "high"; fixed: FixedArray<A, 2> = ["x", "y"]; ws: W[] = ["low", "high"]; wf: FixedArray<W, 2> = ["high", "low"]; wb: W | null = null; }
function root(a: A): void { print(JSON.stringify(JSON.parse<A>(JSON.stringify(a)))); }
function nullable(a: A | null): void { print(JSON.stringify(JSON.parse<A | null>(JSON.stringify(a)))); }
function wire(a: W | null): void { print(JSON.stringify(JSON.parse<W | null>(JSON.stringify(a)))); }
export function main(): void {
  const d = new D();
  print(JSON.stringify(JSON.parse<D>(JSON.stringify(d))));
  d.b = "y"; d.wb = "high";
  print(JSON.stringify(JSON.parse<D>(JSON.stringify(d))));
  d.a = 'quote"'; d.xs = ['quote"', 'back\\slash', "日本"];
  print(JSON.stringify(JSON.parse<D>(JSON.stringify(d))));
  d.a = 'back\\slash'; print(JSON.stringify(JSON.parse<D>(JSON.stringify(d))));
  d.a = "日本"; print(JSON.stringify(JSON.parse<D>(JSON.stringify(d))));
  print(JSON.stringify(JSON.parse<FixedArray<A, 2>>(JSON.stringify(d.fixed))));
  print(JSON.stringify(JSON.parse<W[]>(JSON.stringify(d.ws))));
  const parsed = JSON.parse<A>('"\\u0078"');
  print(`${parsed === "x"} ${parsed}`);
  switch (parsed) {
    case "x": print("x"); break;
    case "y": print("y"); break;
    case 'quote"': print("quote"); break;
    case 'back\\slash': print("backslash"); break;
    case "日本": print("日本"); break;
  }
  root("x"); root('quote"'); root('back\\slash'); root("日本");
  nullable(null); nullable("y"); wire(null); wire("low");
  print(JSON.stringify(JSON.parse<V>(JSON.stringify(new V()))));
  print(JSON.stringify(JSON.parse<A[]>(JSON.stringify(d.xs))));
  print(JSON.stringify(JSON.parse<W>(JSON.stringify(d.w))));
}
