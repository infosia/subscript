// corpus: accept/a552-a-nullable-value-class
// purpose: compiler.md §409: value classes have a nullable form.
// exercises: nullable, value-class, narrowing, array, generic
// questions: compiler.md §409 rules 1 to 4
// tsc: accepts; js-comparable: yes
@ValueType
class Caps {
  constructor(public maxSubpasses: u32, public maxInputAttachments: u32) {}
}
function query(ok: boolean): Caps | null {
  if (!ok) return null;
  return new Caps(4, 8);
}
class Holder {
  static current: Caps | null = null;
  value: Caps | null = null;
  get(): Caps | null { return this.value; }
}
function identity<T>(x: T): T { return x; }
function show(x: Caps | null): void {
  print(`${x == null}/${x != null}/${x === null}/${x !== null}`);
  print(`${x?.maxSubpasses ?? 0}`);
}
export function main(): void {
  const caps = query(true);
  if (caps != null) print(`maxSubpasses=${caps.maxSubpasses}`);
  print(`none=${query(false) == null}`);
  show(null);
  show(caps);
  const h = new Holder();
  h.value = caps;
  Holder.current = h.get();
  const values: (Caps | null)[] = [null, Holder.current];
  show(identity<Caps | null>(values[1]));
  const x: Caps | null = query(true);
  const y: Caps | null = x;
  if (x !== null) x.maxSubpasses = 9;
  if (y !== null) print(`shared=${y.maxSubpasses}`);
  const fallback = query(false) ?? new Caps(3, 6);
  print(`fallback=${fallback.maxSubpasses}`);
  const d: Caps | null = query(false);
  const p: Caps | null = query(true);
  const direct: Caps | null = p ?? d;
  if (p !== null) p.maxSubpasses = 12;
  if (direct !== null) print(`coalesce=${direct.maxSubpasses}`);
  const oh: Holder | null = new Holder();
  if (oh !== null) oh.value = query(true);
  const optional: Caps | null = oh?.value ?? d;
  if (oh !== null && oh.value !== null) oh.value.maxSubpasses = 13;
  if (optional !== null) print(`optional=${optional.maxSubpasses}`);
  const q: Caps | null = query(true);
  const array: (Caps | null)[] = [q ?? d];
  if (q !== null) q.maxSubpasses = 14;
  const element = array[0];
  if (element !== null) print(`array=${element.maxSubpasses}`);
}
