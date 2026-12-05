// corpus: accept/a549-an-optional-value-parameter
// purpose: compiler.md §406: an optional parameter of a value type is absent or a value.
// exercises: optional-parameter, presence-test, narrowing, async, interface
// questions: compiler.md §406 rules 1 to 7 and 9
// tsc: accepts; js-comparable: yes
function ValueType<T>(value: T): T {
  return value;
}

enum Mode {
  Fast,
  Slow,
}

@ValueType
class Span {
  start: i32;
  end: i32;

  constructor(start: i32, end: i32) {
    this.start = start;
    this.end = end;
  }
}

interface Scaler {
  scale(factor: f64): f64;
}

function w(data: u8[], k: i32 = 2, dataOffset?: u64, size?: u64): string {
  const base: u64 = (data.length + k) as u64;
  if (dataOffset === undefined && size === undefined) {
    return `none ${base}`;
  }
  const offset: u64 = dataOffset !== undefined ? dataOffset : 0;
  if (size === undefined) {
    return `offset ${offset}`;
  }
  return `both ${offset} ${size}`;
}

function assign(n?: u64): u64 {
  n = 4;
  n += 1;
  return n;
}

function describe(mode?: Mode): string {
  if (undefined === mode) {
    return "mode absent";
  }
  return mode === Mode.Fast ? "mode fast" : "mode slow";
}

class Gauge implements Scaler {
  label: string;

  constructor(label: string, loud?: boolean) {
    this.label = loud !== undefined && loud ? label.toUpperCase() : label;
  }

  scale(factor?: f64): f64 {
    if (factor == undefined) {
      return 1.5;
    }
    return factor * 2.0;
  }

  static width(span?: Span): i32 {
    if (span != undefined) {
      return span.end - span.start;
    }
    return -1;
  }
}

function viaInterface<T extends Scaler>(scaler: T): f64 {
  return scaler.scale(4.0);
}

async function count(limit?: u64): Promise<string> {
  await Context.suspend();
  if (limit === undefined) {
    return "count absent";
  }
  return `count ${limit}`;
}

export async function main(): Promise<void> {
  const d: u8[] = [1, 2, 3];
  print(w(d));
  print(w(d, 1, 16));
  print(w(d, 1, 16, 32));
  print(w(d, 1, 0, 0));
  print(`${assign()} ${assign(9)}`);
  print(`${describe()} ${describe(Mode.Fast)} ${describe(Mode.Slow)}`);
  const quiet = new Gauge("gauge");
  const loud = new Gauge("gauge", true);
  print(`${quiet.label} ${loud.label} ${quiet.scale()} ${quiet.scale(0)}`);
  print(`${Gauge.width()} ${Gauge.width(new Span(2, 7))} ${viaInterface(loud)}`);
  print(await count());
  print(await count(0));
}
