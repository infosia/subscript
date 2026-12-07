// corpus: accept/a555-array-copies-are-new-arrays
// purpose: compiler.md §410: array copies have independent storage.
// exercises: array, slice, concat, splice, spread
// questions: compiler.md §410 rule 7
// tsc: accepts; js-comparable: yes
class P { constructor(public v: i32) {} }
function testu8(): void {
  {
    const a: u8[] = [1 as u8, 2 as u8, 3 as u8];
    const b: u8[] = [2 as u8];
    const c: u8[] = a.slice(1);
    c[0] = 9 as u8;
    print("u8/slice1/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8 as u8;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8 as u8);
    c.push(7 as u8);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: u8[] = [1 as u8, 2 as u8, 3 as u8];
    const b: u8[] = [2 as u8];
    const c: u8[] = a.slice(0);
    c[0] = 9 as u8;
    print("u8/slice0/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8 as u8;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8 as u8);
    c.push(7 as u8);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: u8[] = [1 as u8, 2 as u8, 3 as u8];
    const b: u8[] = [2 as u8];
    const c: u8[] = a.concat(b);
    c[0] = 9 as u8;
    print("u8/concat/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8 as u8;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8 as u8);
    c.push(7 as u8);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: u8[] = [1 as u8, 2 as u8, 3 as u8];
    const b: u8[] = [2 as u8];
    const c: u8[] = a.slice(0).splice(0, 2);
    c[0] = 9 as u8;
    print("u8/splice/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8 as u8;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8 as u8);
    c.push(7 as u8);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: u8[] = [1 as u8, 2 as u8, 3 as u8];
    const b: u8[] = [2 as u8];
    const c: u8[] = [...a, ...b];
    c[0] = 9 as u8;
    print("u8/spread/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8 as u8;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8 as u8);
    c.push(7 as u8);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  const empty: u8[] = [];
  print(`empty=${empty.slice().length}`);
  const one: u8[] = [1 as u8];
  const joined = one.concat(empty);
  print(`concat-empty=${joined.length}`);
  print(`${joined[0]}`);
}
function testf64(): void {
  {
    const a: f64[] = [1.5, 2.5, 3.5];
    const b: f64[] = [2.5];
    const c: f64[] = a.slice(1);
    c[0] = 9.5;
    print("f64/slice1/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8.5;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8.5);
    c.push(7.5);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: f64[] = [1.5, 2.5, 3.5];
    const b: f64[] = [2.5];
    const c: f64[] = a.slice(0);
    c[0] = 9.5;
    print("f64/slice0/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8.5;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8.5);
    c.push(7.5);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: f64[] = [1.5, 2.5, 3.5];
    const b: f64[] = [2.5];
    const c: f64[] = a.concat(b);
    c[0] = 9.5;
    print("f64/concat/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8.5;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8.5);
    c.push(7.5);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: f64[] = [1.5, 2.5, 3.5];
    const b: f64[] = [2.5];
    const c: f64[] = a.slice(0).splice(0, 2);
    c[0] = 9.5;
    print("f64/splice/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8.5;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8.5);
    c.push(7.5);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: f64[] = [1.5, 2.5, 3.5];
    const b: f64[] = [2.5];
    const c: f64[] = [...a, ...b];
    c[0] = 9.5;
    print("f64/spread/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = 8.5;
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push(8.5);
    c.push(7.5);
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  const empty: f64[] = [];
  print(`empty=${empty.slice().length}`);
  const one: f64[] = [1.5];
  const joined = one.concat(empty);
  print(`concat-empty=${joined.length}`);
  print(`${joined[0]}`);
}
function teststring(): void {
  {
    const a: string[] = ["a", "b", "c"];
    const b: string[] = ["b"];
    const c: string[] = a.slice(1);
    c[0] = "x";
    print("string/slice1/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = "y";
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push("y");
    c.push("z");
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: string[] = ["a", "b", "c"];
    const b: string[] = ["b"];
    const c: string[] = a.slice(0);
    c[0] = "x";
    print("string/slice0/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = "y";
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push("y");
    c.push("z");
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: string[] = ["a", "b", "c"];
    const b: string[] = ["b"];
    const c: string[] = a.concat(b);
    c[0] = "x";
    print("string/concat/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = "y";
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push("y");
    c.push("z");
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: string[] = ["a", "b", "c"];
    const b: string[] = ["b"];
    const c: string[] = a.slice(0).splice(0, 2);
    c[0] = "x";
    print("string/splice/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = "y";
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push("y");
    c.push("z");
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  {
    const a: string[] = ["a", "b", "c"];
    const b: string[] = ["b"];
    const c: string[] = [...a, ...b];
    c[0] = "x";
    print("string/spread/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i]}`);
    a[1] = "y";
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
    c.push("y");
    c.push("z");
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i]}`);
  }
  const empty: string[] = [];
  print(`empty=${empty.slice().length}`);
  const one: string[] = ["a"];
  const joined = one.concat(empty);
  print(`concat-empty=${joined.length}`);
  print(`${joined[0]}`);
}
function testP(): void {
  {
    const a: P[] = [new P(1), new P(2), new P(3)];
    const b: P[] = [new P(2)];
    const c: P[] = a.slice(1);
    c[0] = new P(9);
    print("P/slice1/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i].v}`);
    a[1] = new P(8);
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
    c.push(new P(8));
    c.push(new P(7));
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
  }
  {
    const a: P[] = [new P(1), new P(2), new P(3)];
    const b: P[] = [new P(2)];
    const c: P[] = a.slice(0);
    c[0] = new P(9);
    print("P/slice0/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i].v}`);
    a[1] = new P(8);
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
    c.push(new P(8));
    c.push(new P(7));
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
  }
  {
    const a: P[] = [new P(1), new P(2), new P(3)];
    const b: P[] = [new P(2)];
    const c: P[] = a.concat(b);
    c[0] = new P(9);
    print("P/concat/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i].v}`);
    a[1] = new P(8);
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
    c.push(new P(8));
    c.push(new P(7));
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
  }
  {
    const a: P[] = [new P(1), new P(2), new P(3)];
    const b: P[] = [new P(2)];
    const c: P[] = a.slice(0).splice(0, 2);
    c[0] = new P(9);
    print("P/splice/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i].v}`);
    a[1] = new P(8);
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
    c.push(new P(8));
    c.push(new P(7));
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
  }
  {
    const a: P[] = [new P(1), new P(2), new P(3)];
    const b: P[] = [new P(2)];
    const c: P[] = [...a, ...b];
    c[0] = new P(9);
    print("P/spread/source");
    for (let i = 0; i < a.length; i += 1) print(`${a[i].v}`);
    a[1] = new P(8);
    print("result");
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
    c.push(new P(8));
    c.push(new P(7));
    print(`length=${c.length}`);
    for (let i = 0; i < c.length; i += 1) print(`${c[i].v}`);
  }
  const empty: P[] = [];
  print(`empty=${empty.slice().length}`);
  const one: P[] = [new P(1)];
  const joined = one.concat(empty);
  print(`concat-empty=${joined.length}`);
  print(`${joined[0].v}`);
}
export function main(): void { testu8(); testf64(); teststring(); testP(); }
