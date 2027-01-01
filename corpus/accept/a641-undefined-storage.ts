// corpus: accept/a641-undefined-storage
// purpose: Every concrete storage position prints its stored value.
// exercises: undefined, fields, parameters, globals, narrowing
// questions: compiler.md §455
// js-comparable: yes
// tsc: accepts
class A { x: i32 = 7; }
class Box<T> { constructor(public value: T) {} }
@ValueType
class V { x: i32 = 3; }
function read_cls(a: A | undefined): void { if (a !== undefined) { print(`${a.x}`); } else { print("absent"); } }
function use_cls(a: A | undefined, v: A): void { a = v; read_cls(a); }
class S_cls {
  f: A | undefined;
  static s: A | undefined = undefined;
  constructor(public p: A | undefined, a: A | undefined, v: A) { a = v; read_cls(a); }
  method(a: A | undefined, v: A): void { a = v; read_cls(a); }
}
let g_cls: A | undefined = undefined;
const c_cls: A | undefined = new A();
function read_arr(a: A[] | undefined): void { if (a !== undefined) { print(`${a[0].x}`); } else { print("absent"); } }
function use_arr(a: A[] | undefined, v: A[]): void { a = v; read_arr(a); }
class S_arr {
  f: A[] | undefined;
  static s: A[] | undefined = undefined;
  constructor(public p: A[] | undefined, a: A[] | undefined, v: A[]) { a = v; read_arr(a); }
  method(a: A[] | undefined, v: A[]): void { a = v; read_arr(a); }
}
let g_arr: A[] | undefined = undefined;
const c_arr: A[] | undefined = [new A()];
function makeMap(): Map<string, A> { const m = new Map<string, A>(); m.set("a", new A()); return m; }
function read_map(a: Map<string, A> | undefined): void { if (a !== undefined) { print(`${a.size}`); } else { print("absent"); } }
function use_map(a: Map<string, A> | undefined, v: Map<string, A>): void { a = v; read_map(a); }
class S_map {
  f: Map<string, A> | undefined;
  static s: Map<string, A> | undefined = undefined;
  constructor(public p: Map<string, A> | undefined, a: Map<string, A> | undefined, v: Map<string, A>) { a = v; read_map(a); }
  method(a: Map<string, A> | undefined, v: Map<string, A>): void { a = v; read_map(a); }
}
let g_map: Map<string, A> | undefined = undefined;
const c_map: Map<string, A> | undefined = makeMap();
function read_str(a: string | undefined): void { if (a !== undefined) { print(`${a}`); } else { print("absent"); } }
function use_str(a: string | undefined, v: string): void { a = v; read_str(a); }
class S_str {
  f: string | undefined;
  static s: string | undefined = undefined;
  constructor(public p: string | undefined, a: string | undefined, v: string) { a = v; read_str(a); }
  method(a: string | undefined, v: string): void { a = v; read_str(a); }
}
let g_str: string | undefined = undefined;
const c_str: string | undefined = "ok";
function read_fun(a: (() => A) | undefined): void { if (a !== undefined) { print(`${a().x}`); } else { print("absent"); } }
function use_fun(a: (() => A) | undefined, v: (() => A)): void { a = v; read_fun(a); }
class S_fun {
  f: (() => A) | undefined;
  static s: (() => A) | undefined = undefined;
  constructor(public p: (() => A) | undefined, a: (() => A) | undefined, v: (() => A)) { a = v; read_fun(a); }
  method(a: (() => A) | undefined, v: (() => A)): void { a = v; read_fun(a); }
}
let g_fun: (() => A) | undefined = undefined;
const c_fun: (() => A) | undefined = (): A => new A();
function read_gen(a: Box<A> | undefined): void { if (a !== undefined) { print(`${a.value.x}`); } else { print("absent"); } }
function use_gen(a: Box<A> | undefined, v: Box<A>): void { a = v; read_gen(a); }
class S_gen {
  f: Box<A> | undefined;
  static s: Box<A> | undefined = undefined;
  constructor(public p: Box<A> | undefined, a: Box<A> | undefined, v: Box<A>) { a = v; read_gen(a); }
  method(a: Box<A> | undefined, v: Box<A>): void { a = v; read_gen(a); }
}
let g_gen: Box<A> | undefined = undefined;
const c_gen: Box<A> | undefined = new Box<A>(new A());
function read_gstr(a: Box<string> | undefined): void { if (a !== undefined) { print(`${a.value}`); } else { print("absent"); } }
function use_gstr(a: Box<string> | undefined, v: Box<string>): void { a = v; read_gstr(a); }
class S_gstr {
  f: Box<string> | undefined;
  static s: Box<string> | undefined = undefined;
  constructor(public p: Box<string> | undefined, a: Box<string> | undefined, v: Box<string>) { a = v; read_gstr(a); }
  method(a: Box<string> | undefined, v: Box<string>): void { a = v; read_gstr(a); }
}
let g_gstr: Box<string> | undefined = undefined;
const c_gstr: Box<string> | undefined = new Box<string>("box");
function read_val(a: V | undefined): void { if (a !== undefined) { print(`${a.x}`); } else { print("absent"); } }
function use_val(a: V | undefined, v: V): void { a = v; read_val(a); }
class S_val {
  f: V | undefined;
  static s: V | undefined = undefined;
  constructor(public p: V | undefined, a: V | undefined, v: V) { a = v; read_val(a); }
  method(a: V | undefined, v: V): void { a = v; read_val(a); }
}
let g_val: V | undefined = undefined;
const c_val: V | undefined = new V();
export function main(): void {
  const v_cls = new A(); const h_cls = new S_cls(undefined, undefined, v_cls);
  h_cls.f = v_cls; read_cls(h_cls.f); S_cls.s = v_cls; read_cls(S_cls.s);
  h_cls.p = v_cls; read_cls(h_cls.p); use_cls(undefined, v_cls); h_cls.method(undefined, v_cls);
  g_cls = v_cls; read_cls(g_cls); read_cls(c_cls);
  const v_arr = [new A()]; const h_arr = new S_arr(undefined, undefined, v_arr);
  h_arr.f = v_arr; read_arr(h_arr.f); S_arr.s = v_arr; read_arr(S_arr.s);
  h_arr.p = v_arr; read_arr(h_arr.p); use_arr(undefined, v_arr); h_arr.method(undefined, v_arr);
  g_arr = v_arr; read_arr(g_arr); read_arr(c_arr);
  const v_map = makeMap(); const h_map = new S_map(undefined, undefined, v_map);
  h_map.f = v_map; read_map(h_map.f); S_map.s = v_map; read_map(S_map.s);
  h_map.p = v_map; read_map(h_map.p); use_map(undefined, v_map); h_map.method(undefined, v_map);
  g_map = v_map; read_map(g_map); read_map(c_map);
  const v_str = "ok"; const h_str = new S_str(undefined, undefined, v_str);
  h_str.f = v_str; read_str(h_str.f); S_str.s = v_str; read_str(S_str.s);
  h_str.p = v_str; read_str(h_str.p); use_str(undefined, v_str); h_str.method(undefined, v_str);
  g_str = v_str; read_str(g_str); read_str(c_str);
  const v_fun = (): A => new A(); const h_fun = new S_fun(undefined, undefined, v_fun);
  h_fun.f = v_fun; read_fun(h_fun.f); S_fun.s = v_fun; read_fun(S_fun.s);
  h_fun.p = v_fun; read_fun(h_fun.p); use_fun(undefined, v_fun); h_fun.method(undefined, v_fun);
  g_fun = v_fun; read_fun(g_fun); read_fun(c_fun);
  const v_gen = new Box<A>(new A()); const h_gen = new S_gen(undefined, undefined, v_gen);
  h_gen.f = v_gen; read_gen(h_gen.f); S_gen.s = v_gen; read_gen(S_gen.s);
  h_gen.p = v_gen; read_gen(h_gen.p); use_gen(undefined, v_gen); h_gen.method(undefined, v_gen);
  g_gen = v_gen; read_gen(g_gen); read_gen(c_gen);
  const v_gstr = new Box<string>("box"); const h_gstr = new S_gstr(undefined, undefined, v_gstr);
  h_gstr.f = v_gstr; read_gstr(h_gstr.f); S_gstr.s = v_gstr; read_gstr(S_gstr.s);
  h_gstr.p = v_gstr; read_gstr(h_gstr.p); use_gstr(undefined, v_gstr); h_gstr.method(undefined, v_gstr);
  g_gstr = v_gstr; read_gstr(g_gstr); read_gstr(c_gstr);
  const v_val = new V(); const h_val = new S_val(undefined, undefined, v_val);
  h_val.f = v_val; read_val(h_val.f); S_val.s = v_val; read_val(S_val.s);
  h_val.p = v_val; read_val(h_val.p); use_val(undefined, v_val); h_val.method(undefined, v_val);
  g_val = v_val; read_val(g_val); read_val(c_val);
}
