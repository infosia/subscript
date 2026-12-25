// corpus: accept/a556-same-method-name-in-two-classes
// purpose: compiler.md §411: method parameters use the receiver class.
// exercises: method, nullable, value-class, async, array, alias
// questions: compiler.md §411 rule 1
// tsc: accepts; js-comparable: yes
@ValueType
class Id { constructor(readonly plan: u32, readonly index: u32) {} }
class Holder { read(id: Id | null): string { return id === null ? "null" : `${id.index}`; } }
class Other { read(): string { return "empty"; } }
class Required { load(id: Id): string { return `${id.index}`; } }
class Optional { load(id: Id | null): string { return id === null ? "null" : `${id.index}`; } }
class AsyncHolder { async fetch(id: Id | null): Promise<string> { return id === null ? "null" : `${id.index}`; } }
class AsyncOther { async fetch(): Promise<string> { return "async-empty"; } }
class Stack { n: i32 = 0; push(n: i32): void { this.n += n; } }
type A = "x" | "y";
class AliasHolder { pick(a: A | null): string { return a === null ? "null" : a; } }
class AliasOther { pick(): string { return "alias-empty"; } }
export async function main(): Promise<void> {
  print(new Holder().read(new Id(0, 1)));
  print(new Holder().read(null));
  print(new Other().read());
  print(new Required().load(new Id(0, 7)));
  print(new Optional().load(new Id(0, 8)));
  print(await new AsyncHolder().fetch(new Id(0, 9)));
  print(await new AsyncHolder().fetch(null));
  print(await new AsyncOther().fetch());
  const a: (Id | null)[] = [];
  a.push(new Id(0, 7));
  const s = new Stack(); s.push(2); print(`${s.n}`);
  const e = a[0]; print(e === null ? "null" : `${e.index}`);
  const alias: A = "y";
  print(new AliasHolder().pick(alias));
  print(new AliasHolder().pick("x"));
  print(new AliasHolder().pick(null));
  print(new AliasOther().pick());
}
