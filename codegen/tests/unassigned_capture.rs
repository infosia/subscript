//! Three-tier evidence for compiler.md §371 acceptance items 2 and 6: a
//! lambda captures a parameter or a `let` that no assignment names, as it
//! captures a `const` local.
use subscript_codegen::{
    interpreter::interpret, lir::lower_module, run_c_aot, run_jit, run_jit_with_memory_accounting,
};
use subscript_compiler::{check_program, SourceFile};

/// The output of each tier, after a check that they are equal.
fn three_tiers(name: &str, source: &str) -> Vec<u8> {
    let files = [SourceFile::new(name, source)];
    let module = check_program(&files).unwrap_or_else(|errors| panic!("{name}: {errors:?}"));
    let interpreted = interpret(&lower_module(&module).unwrap()).unwrap();
    let developed = run_jit(&files).unwrap();
    let shipped = run_c_aot(&files).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&developed),
        String::from_utf8_lossy(&interpreted),
        "{name}: development tier and interpreter"
    );
    assert_eq!(
        String::from_utf8_lossy(&shipped),
        String::from_utf8_lossy(&interpreted),
        "{name}: ship tier and interpreter"
    );
    interpreted
}

// Cost (debug): one check and three runs, with one C compilation.
#[test]
fn the_accept_entry_matches_its_golden_in_three_tiers() {
    let source = include_str!("../../corpus/accept/a523-capture-of-an-unassigned-binding.ts");
    let expected =
        include_bytes!("../../corpus/accept/a523-capture-of-an-unassigned-binding.expected");
    assert_eq!(three_tiers("a523.ts", source), expected);
}

/// One parameter and one unassigned `let` of each type, each captured by a
/// lambda that leaves its function and by a lambda that stays in it. The
/// expected text is checked by hand.
const VALUES: &str = r#"
class Box { n: i32 = 0; constructor(n: i32) { this.n = n; } }
function double(x: i32): i32 { return x * 2; }

function ints(p: i32): () => string {
  let l: i32 = p + 1;
  const stay = (): i32 => p + l;
  const s = stay();
  return (): string => `${p} ${l} ${s}`;
}
function floats(p: f64): () => string {
  let l: f64 = p * 2.0;
  return (): string => `${p} ${l}`;
}
function strings(p: string): () => string {
  let l: string = `${p}!`;
  return (): string => `${p} ${l} ${p.length + l.length}`;
}
function boxes(p: Box): () => string {
  let l: Box = new Box(p.n + 10);
  return (): string => `${p.n} ${l.n}`;
}
function arrays(p: i32[]): () => string {
  let l: i32[] = [p.length, 9];
  return (): string => `${p.join(",")} ${l.join(",")}`;
}
function functions(p: (x: i32) => i32): () => string {
  let l: (x: i32) => i32 = (x: i32): i32 => p(x) + 1;
  return (): string => `${p(3)} ${l(3)}`;
}
function* generated(k: i32): Generator<i32> {
  let m: i32 = k * 3;
  const f = (): i32 => k + m;
  yield f();
  yield f() + 1;
}
async function later(k: string): Promise<string> {
  let tail: string = "?";
  const job = async (): Promise<string> => `${k}${tail}`;
  await Context.suspend();
  return await job();
}

export async function main(): Promise<void> {
  print(ints(4)());
  print(floats(1.5)());
  print(strings("ab")());
  print(boxes(new Box(7))());
  print(arrays([5, 6])());
  print(functions(double)());
  for (const v of generated(2)) { print(`${v}`); }
  print(await later("q"));
}
"#;

// Cost (debug): one check and three runs, with one C compilation.
#[test]
fn each_type_of_captured_binding_has_one_value_in_three_tiers() {
    assert_eq!(
        String::from_utf8(three_tiers("values.ts", VALUES)).unwrap(),
        "4 5 9\n1.5 3\nab ab! 5\n7 17\n5,6 2,9\n6 7\n8\n9\nq?\n"
    );
}

/// A parameter of a reference type that an owned environment holds stays
/// alive across a collection.
const COLLECTED: &str = r#"
class Box { n: i32 = 0; constructor(n: i32) { this.n = n; } }
function keep(p: Box, s: string): () => string {
  return (): string => `${p.n} ${s}`;
}
async function hold(p: Box, s: string): Promise<string> {
  const job = async (): Promise<string> => `${p.n}:${s}`;
  const handle = job();
  Context.collect();
  return await handle;
}
export async function main(): Promise<void> {
  const fs: (() => string)[] = [];
  for (let i: i32 = 0; i < 3; i++) {
    fs.push(keep(new Box(i), `s${i}`));
  }
  let total: i32 = 0;
  for (let i: i32 = 0; i < 50; i++) {
    total += new Box(i).n;
  }
  print(`${total}`);
  Context.collect();
  for (const f of fs) { print(f()); }
  print(await hold(new Box(8), "held"));
}
"#;

// Cost (debug): one check and three runs, with one C compilation.
#[test]
fn a_collection_keeps_a_captured_reference_parameter() {
    assert_eq!(
        String::from_utf8(three_tiers("collected.ts", COLLECTED)).unwrap(),
        "1225\n0 s0\n1 s1\n2 s2\n8:held\n"
    );
}

/// A default value of an inner lambda captures a parameter and a `let` of
/// the enclosing function. The caller of the inner lambda evaluates the
/// default in the frame of the enclosing function.
const OUTER_DEFAULTS: &str = r#"
function outer(k: i32): i32 {
  let m: i32 = k + 1;
  const g = (x: () => i32 = (): i32 => k * 10 + m): i32 => x();
  return g();
}
export function main(): void {
  print(`${outer(3)}`);
}
"#;

// Cost (debug): one check and three runs, with one C compilation.
#[test]
fn a_default_lambda_captures_an_enclosing_parameter_in_three_tiers() {
    assert_eq!(
        String::from_utf8(three_tiers("outer-defaults.ts", OUTER_DEFAULTS)).unwrap(),
        "34\n"
    );
}

/// A default value is a lambda that captures an earlier parameter, in a
/// lambda, a function, a method, and a constructor (compiler.md §371 rule 5).
const DEFAULTS: &str = r#"
const top = (k: i32, f: () => i32 = (): i32 => k * 3): i32 => f();
function plain(k: i32, f: () => i32 = (): i32 => k + 100): i32 { return f(); }
class C {
  v: i32 = 0;
  constructor(k: i32, f: () => i32 = (): i32 => k * 2) { this.v = f(); }
  m(k: i32, f: () => i32 = (): i32 => k - 1): i32 { return f(); }
}
export function main(): void {
  print(`${top(5)} ${plain(7)} ${new C(4).v} ${new C(1).m(9)} ${plain(7, (): i32 => 0)}`);
}
"#;

// Cost (debug): one check and three runs, with one C compilation.
#[test]
fn a_default_lambda_captures_an_earlier_parameter_in_three_tiers() {
    assert_eq!(
        String::from_utf8(three_tiers("defaults.ts", DEFAULTS)).unwrap(),
        "15 107 8 8 0\n"
    );
}

/// A lambda that leaves its function owns a counted parameter, as it owns a
/// counted `const` (compiler.md §371 rule 4).
const COUNTED: &str = r#"
async function work(n: i32): Promise<i32> { return n; }
function later(h: Promise<i32>): () => Promise<i32> {
  return (): Promise<i32> => h;
}
function laterConst(): () => Promise<i32> {
  const h: Promise<i32> = work(9);
  return (): Promise<i32> => h;
}
export async function main(): Promise<void> {
  const f = later(work(7));
  Context.collect();
  print(`${await f()} ${await laterConst()()}`);
}
"#;

// Cost (debug): one check and three runs, with one C compilation.
#[test]
fn a_counted_parameter_in_an_escaping_lambda_has_one_value_in_three_tiers() {
    assert_eq!(
        String::from_utf8(three_tiers("counted.ts", COUNTED)).unwrap(),
        "7 9\n"
    );
}

/// Each kind of default helper returns a lambda that captures an earlier
/// parameter: a lambda, a function, a method, a constructor, an async
/// function, and a generator; a conditional and parentheses around the
/// lambda; and a default that calls its lambda (compiler.md §371 rule 5a).
const DEFAULT_KINDS: &str = r#"
function named(): i32 { return -1; }
async function later(k: i32, f: () => i32 = (): i32 => k * 5): Promise<i32> {
  await Context.suspend();
  return f();
}
function* values(k: i32, f: () => i32 = (): i32 => k + 1): Generator<i32> {
  yield f();
  yield f() * 2;
}
function pick(c: boolean, k: i32, f: () => i32 = c ? (): i32 => k : named): i32 { return f(); }
function wrapped(k: i32, f: () => i32 = ((): i32 => k - 2)): i32 { return f(); }
function called(k: i32, v: i32 = ((): i32 => k * 2)()): i32 { return v; }
class Holder {
  read: () => i32;
  constructor(k: i32, f: () => i32 = (): i32 => k + 40) { this.read = f; }
  m(k: i32): i32 {
    const g = (x: () => i32 = (): i32 => k * 3): i32 => x();
    return g();
  }
}
class Outer {
  v: i32 = 0;
  constructor(k: i32) {
    const g = (x: () => i32 = (): i32 => k + 7): i32 => x();
    this.v = g();
  }
}
export async function main(): Promise<void> {
  print(`${await later(3)} ${await later(3, (): i32 => 1)}`);
  for (const v of values(4)) { print(`${v}`); }
  print(`${pick(true, 6)} ${pick(false, 6)} ${wrapped(9)} ${called(11)} ${called(11, 1)}`);
  const h = new Holder(2);
  Context.collect();
  print(`${h.read()} ${h.m(5)} ${new Outer(1).v}`);
}
"#;

// Cost (debug): one check and three runs, with one C compilation.
#[test]
fn each_default_helper_returns_an_owned_lambda_in_three_tiers() {
    assert_eq!(
        String::from_utf8(three_tiers("default-kinds.ts", DEFAULT_KINDS)).unwrap(),
        "15 1\n5\n10\n6 -1 7 22 1\n42 15 8\n"
    );
}

/// A default lambda captures a counted parameter: a handle and an array of
/// handles. A collection runs between the evaluation of the default and
/// the call of the lambda, and allocations of the same size follow it.
const COUNTED_DEFAULT: &str = r#"
class Box { n: i32 = 0; constructor(n: i32) { this.n = n; } }
async function work(n: i32): Promise<i32> { return n; }
async function one(h: Promise<i32>, f: () => Promise<i32> = (): Promise<i32> => h): Promise<i32> {
  Context.collect();
  const fillers: Box[] = [];
  for (let i: i32 = 0; i < 8; i++) { fillers.push(new Box(i)); }
  return await f() + fillers.length;
}
async function all(hs: Promise<i32>[], f: () => Promise<i32>[] = (): Promise<i32>[] => hs): Promise<i32> {
  Context.collect();
  const fillers: Box[] = [];
  for (let i: i32 = 0; i < 8; i++) { fillers.push(new Box(i)); }
  const values: i32[] = await Promise.all(f());
  return values[0] + values[1];
}
function late(b: Box, f: () => i32 = (): i32 => b.n): i32 {
  Context.collect();
  let total: i32 = 0;
  for (let i: i32 = 0; i < 8; i++) { total += new Box(100 + i).n; }
  return f() * 1000 + total;
}
async function exercise(): Promise<void> {
  print(`${await one(work(3))} ${await all([work(4), work(5)])} ${late(new Box(6))}`);
}
"#;

fn counted_default_program(calls: usize) -> String {
    format!(
        "{COUNTED_DEFAULT}\nexport async function main(): Promise<void> {{ for (let i: i32 = 0; i < {calls}; i++) {{ await exercise(); }} Context.collect(); }}"
    )
}

// Cost (debug): one check and three runs with one C compilation, and two
// development-tier runs with memory accounting.
#[test]
fn a_default_lambda_retains_a_counted_parameter_across_a_collection() {
    assert_eq!(
        String::from_utf8(three_tiers(
            "counted-default.ts",
            &counted_default_program(1)
        ))
        .unwrap(),
        "11 9 6828\n"
    );
    let live: Vec<u64> = [1, 20]
        .into_iter()
        .map(|calls| {
            let files = [SourceFile::new("memory.ts", counted_default_program(calls))];
            run_jit_with_memory_accounting(&files, true)
                .unwrap()
                .1
                .live_bytes
        })
        .collect();
    assert_eq!(live[0], live[1], "{live:?}");
}

/// A lambda written in the default of a lambda parameter owns its
/// environment: a local arrow, a module arrow, an async arrow, an inner
/// arrow of a method, and a default that captures an enclosing `const`.
/// Each function runs at least four times, with other calls between, so a
/// frame that is gone gives a wrong value (compiler.md §371 rule 5a).
const LAMBDA_DEFAULTS: &str = r#"
const top = (k: i32, g: () => i32 = (): i32 => k * 4): i32 => g();
const topAsync = async (k: i32, g: () => i32 = (): i32 => k * 4): Promise<i32> => g();
function noise(n: i32): i32 { const xs: i32[] = [n, n + 1, n + 2]; return xs[2]; }
class M {
  run(k: i32): i32 {
    const g = (j: i32, x: () => i32 = (): i32 => j * 3 + k): i32 => x();
    return g(1) + noise(k) + g(2);
  }
}
export async function main(): Promise<void> {
  const a = (k: i32, g: () => i32 = (): i32 => k * 4): i32 => g();
  print(`${a(2)} ${noise(1)} ${a(5)} ${noise(2)} ${a(7)} ${a(9)}`);
  print(`${top(1)} ${noise(3)} ${top(2)} ${top(3)} ${noise(4)} ${top(4)}`);
  print(`${await topAsync(2)} ${await topAsync(3)} ${noise(5)} ${await topAsync(4)} ${await topAsync(5)}`);
  const m = new M();
  print(`${m.run(1)} ${m.run(2)} ${noise(7)} ${m.run(3)} ${m.run(4)}`);
  const c = 4;
  const p = (k: i32, g: () => i32 = (): i32 => c * 10): i32 => g() + k;
  print(`${p(2)} ${p(5)} ${noise(6)} ${p(7)} ${p(9)}`);
}
"#;

// Cost (debug): one check and three runs, with one C compilation.
#[test]
fn a_lambda_in_a_lambda_default_owns_its_environment_in_three_tiers() {
    assert_eq!(
        String::from_utf8(three_tiers("lambda-defaults.ts", LAMBDA_DEFAULTS)).unwrap(),
        "8 3 20 4 28 36\n4 5 8 12 6 16\n8 12 7 16 20\n14 17 9 20 23\n42 45 8 47 49\n"
    );
}

/// A default that names an existing function value is an assignment
/// (compiler.md §118 rule 4a), and its function gives back the value with
/// the environment that it got (§371 rule 5b): a parameter, a conditional
/// of two parameters, a method and a constructor default, an async function
/// that calls the value after an `await`, a collection before the call, a
/// parameter of an enclosing function, and a captured function value. Each
/// function runs at least four times, with other calls between.
const DEFAULT_ALIAS: &str = r#"
function noise(n: i32): i32 { const xs: i32[] = [n, n + 1, n + 2]; return xs[2]; }
function twice(cb: () => i32, again: () => i32 = cb): i32 { return cb() + again(); }
class C { n: i32 = 5; total(): i32 { return twice((): i32 => this.n); } }
function pick(c: boolean, a: () => i32, b: () => i32, f: () => i32 = c ? a : b): i32 { return f(); }
class H {
  base: i32 = 0;
  constructor(cb: () => i32, again: () => i32 = cb) { this.base = again(); }
  run(cb: () => i32, again: () => i32 = cb): i32 { return again() + 1; }
}
async function later(cb: () => i32, again: () => i32 = cb): Promise<i32> {
  await Context.suspend();
  return again();
}
function collected(cb: () => string, again: () => string = cb): string {
  Context.collect();
  const xs: string[] = [];
  for (let i: i32 = 0; i < 8; i++) { xs.push(`f${i}`); }
  return `${again()}${xs.length}`;
}
function outerFn(cb: () => i32): i32 {
  const g = (x: () => i32 = cb): i32 => x();
  return g();
}
function captured(k: i32): i32 {
  const cbc = (): i32 => k * 7;
  const g = (y: () => i32 = cbc): i32 => y();
  return g();
}
export async function main(): Promise<void> {
  const c = new C();
  const x: i32 = 3;
  print(`${c.total()} ${twice((): i32 => x)} ${noise(1)} ${c.total()} ${twice((): i32 => x + 1)}`);
  const a = (): i32 => x * 10;
  const b = (): i32 => x * 100;
  print(`${pick(true, a, b)} ${noise(2)} ${pick(false, a, b)} ${pick(true, b, a)} ${pick(false, b, a)}`);
  print(`${new H(a).base} ${new H(b).base} ${noise(3)} ${new H(a).run(b)} ${new H(b).run(a)}`);
  print(`${await later(a)} ${await later(b)} ${noise(4)} ${await later(a)} ${await later(b)}`);
  const s: string = "s";
  const sv = (): string => `${s}${x}`;
  print(`${collected(sv)} ${noise(5)} ${collected(sv)} ${collected(sv)} ${collected(sv)}`);
  print(`${outerFn(a)} ${outerFn(b)} ${noise(6)} ${outerFn(a)} ${outerFn(b)}`);
  print(`${captured(1)} ${captured(2)} ${noise(7)} ${captured(3)} ${captured(4)}`);
}
"#;

// Cost (debug): one check and three runs, with one C compilation.
#[test]
fn a_default_that_names_a_function_value_gives_it_back_in_three_tiers() {
    assert_eq!(
        String::from_utf8(three_tiers("default-alias.ts", DEFAULT_ALIAS)).unwrap(),
        "10 6 3 10 8\n30 4 300 300 30\n30 300 5 301 31\n30 300 6 30 300\ns38 7 s38 s38 s38\n30 300 8 30 300\n7 14 9 21 28\n"
    );
}
