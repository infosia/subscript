// corpus: accept/a562-string-expression-parts
// purpose: String expressions preserve part text and evaluation order.
// exercises: template, string-sum, numeric-format, for-of
// questions: compiler.md §421
// tsc: accepts; js-comparable: no C3: Full-width integers differ.

enum Mode { Ready = 3 }
type Text = string;
type Al = "p" | "q";
function part(s: string): string { print(s); return s; }
export function main(): void {
  const a:i8=-8; const b:u8=8; const c:i16=-16; const d:u16=16;
  const e:i32=-32; const f:u32=32; const g:i64=-64; const h:u64=64;
  const x:f32=1.25; const y:f64=-2.5; const alias:Text="alias";
  print(`${a} ${b} ${c} ${d} ${e} ${f} ${g} ${h} ${x} ${y} ${true} ${Mode.Ready} ${alias}`);
  const nan:f64=NaN; const inf:f64=Infinity; const zero:f64=-0.0; const exponent:f64=1e-7;
  print(`${nan} ${inf} ${zero} ${exponent}`);
  for (const ch of "Aあ") { print(`code:${ch}!`); }
  print(`outer:${`inner:${a}`}!`);
  print("a" + ("b" + alias));
  print(alias+"1"+alias+"2"+alias+"3"+alias+"4"+alias);
  print(`${alias}${alias}`);
  print(`xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx${a}`);
  print(`${part("first")}:${part("second")}:${part("third")}`);
  const al:Al="p"; const narrow:f32=0.1 as f32; const half:f16=1.5 as f16;
  print(`${al}:${e}`); print(al + ":" + `${e}`);
  print(`${narrow} ${half}`);
  const lo_i8:i8=-128; const hi_i8:i8=127; print(`${lo_i8} ${hi_i8}`);
  const lo_u8:u8=0; const hi_u8:u8=255; print(`${lo_u8} ${hi_u8}`);
  const lo_i16:i16=-32768; const hi_i16:i16=32767; print(`${lo_i16} ${hi_i16}`);
  const lo_u16:u16=0; const hi_u16:u16=65535; print(`${lo_u16} ${hi_u16}`);
  const lo_i32:i32=-2147483648; const hi_i32:i32=2147483647; print(`${lo_i32} ${hi_i32}`);
  const lo_u32:u32=0; const hi_u32:u32=4294967295; print(`${lo_u32} ${hi_u32}`);
  const lo_i64:i64=-9223372036854775808; const hi_i64:i64=9223372036854775807; print(`${lo_i64} ${hi_i64}`);
  const lo_u64:u64=0; const hi_u64:u64=18446744073709551615; print(`${lo_u64} ${hi_u64}`);
  print(part("one") + part("two") + part("three"));
}
