// corpus: accept/a550-a-nullable-string-literal-alias
// purpose: compiler.md §407: a string-literal alias has a nullable form.
// exercises: string-alias, CEnum, nullable, null-test, narrowing, nullish-coalescing
// questions: compiler.md §407 rules 1 to 5, 9, and 10
// tsc: accepts; js-comparable: yes
type Depth = "depth24plus" | "depth32float";
type Wire = CEnum<{ low: 3; high: 0; }>;

class Pass {
  stencil: Depth | null = null;
  static fallback: Depth | null = "depth32float";

  constructor(readonly depth: Depth | null) {}

  depthName(): string {
    if (this.depth === null) {
      return "none";
    }
    return `${this.depth}`;
  }

  pick(other: Depth | null): Depth | null {
    return other ?? this.depth;
  }
}

class Slot<T> {
  value: T | null = null;
}

function maybe<T>(flag: boolean, value: T): T | null {
  return flag ? value : null;
}

let current: Depth | null = null;

function depthKey(depth: Depth | null): string {
  if (depth == null) {
    return "none";
  }
  return `${depth}`;
}

function describe(depth: Depth): string {
  return `depth=${depth}`;
}

function firstOf(a: Depth | null, b: Depth | null): Depth | null {
  return a !== null ? a : b;
}

function isDeep(depth: Depth | null): string {
  return `${depth === "depth24plus"}/${"depth32float" !== depth}`;
}

function wireName(wire: Wire | null): string {
  if (null === wire) {
    return "wire none";
  }
  return `wire ${wire}`;
}

function same(a: Depth | null, b: Depth | null): string {
  return `${a === b}/${a !== b}/${a == b}/${a != b}`;
}

export function main(): void {
  const pass = new Pass(null);
  print(pass.depthName());
  print(depthKey(pass.depth));
  print(depthKey("depth24plus"));
  const deep = new Pass("depth24plus");
  print(deep.depthName());

  let local: Depth | null = null;
  print(`${local === null}/${null === local}/${local == null}/${null == local}`);
  print(`${local !== null}/${null !== local}/${local != null}/${null != local}`);
  local = "depth32float";
  print(describe(local));
  print(`${local}`);

  const picked = firstOf(null, "depth24plus");
  print(picked === null ? "picked none" : `picked ${picked}`);
  if (picked !== null) {
    print(describe(picked));
  }

  print(same(null, null));
  print(same(null, "depth24plus"));
  print(same("depth24plus", null));
  print(same("depth24plus", "depth24plus"));
  print(same("depth24plus", "depth32float"));
  const member: Depth | null = firstOf("depth24plus", null);
  print(`${member === "depth24plus"}/${member !== "depth32float"}/${"depth24plus" === member}`);

  print(isDeep(null));
  print(isDeep("depth24plus"));
  print(isDeep("depth32float"));

  const fallback = pass.depth ?? "depth32float";
  print(describe(fallback));
  const kept: Depth | null = pass.depth ?? null;
  print(depthKey(kept));
  print(depthKey(deep.pick(null)));
  print(depthKey(pass.pick(null)));

  print(depthKey(current));
  current ??= "depth24plus";
  print(describe(current));
  current ??= "depth32float";
  print(describe(current));

  print(depthKey(Pass.fallback));
  Pass.fallback = null;
  print(depthKey(Pass.fallback));

  print(depthKey(pass.stencil));
  pass.stencil = "depth32float";
  print(depthKey(pass.stencil));

  const toKey = (depth: Depth | null): string => (depth === null ? "lambda none" : `lambda ${depth}`);
  print(toKey(null));
  print(toKey("depth32float"));

  print(wireName(null));
  print(wireName("low"));
  print(wireName("high"));
  const wire: Wire | null = "high";
  print(`${wire === "high"}/${wire === null}`);

  const slot = new Slot<Depth>();
  print(depthKey(slot.value));
  slot.value = "depth24plus";
  print(depthKey(slot.value));
  print(depthKey(maybe<Depth>(false, "depth32float")));
  print(depthKey(maybe<Depth>(true, "depth32float")));

  let cursor: Depth | null = "depth24plus";
  for (let j = 0; j < 2; j++) {
    print(cursor === null ? "loop none" : `loop ${cursor}`);
    cursor = null;
  }
  let pending: Depth | null = "depth32float";
  while (pending !== null) {
    print(`while ${pending}`);
    pending = null;
  }

  const depths: Depth[] = ["depth32float", "depth24plus"];
  const firstDepth = depths.reduce((acc: Depth | null, d: Depth): Depth | null => acc ?? d, null);
  print(depthKey(firstDepth));
  const firstTyped = depths.reduce<Depth | null>((acc, d) => acc ?? d, null);
  print(depthKey(firstTyped));
  const lastDepth = depths.reduceRight((acc: Depth | null, d: Depth): Depth | null => acc ?? d, null);
  print(depthKey(lastDepth));
  const lastTyped = depths.reduceRight<Depth | null>((acc, d) => acc ?? d, null);
  print(depthKey(lastTyped));
}
