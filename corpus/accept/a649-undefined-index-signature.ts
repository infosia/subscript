// corpus: accept/a649-undefined-index-signature
// purpose: Uses undefined through class index accessors.
// exercises: undefined, class-index-signature, logical-assignment
// questions: compiler.md §460
// tsc: accepts; js-comparable: no C10: Indexed access calls methods in this language.
class A { n:i32=7; }
class H {
  [i:i32]:A|undefined;
  v:A|undefined=undefined;
  get(i:i32):A|undefined { return this.v; }
  set(i:i32,v:A|undefined):void { this.v=v; }
}
export function main():void {
  const h=new H();
  print(`${h[0]?.n ?? -1}`);
  h[0]=new A(); print(`${h[0]?.n ?? -1}`);
  h[0]=undefined; print(`${h[0] === undefined}`);
  h[0] ??= new A(); print(`${h[0]?.n ?? -1}`);
  h[0] &&= undefined; print(`${h[0] === undefined}`);
  h[0] ||= new A(); print(`${h[0]?.n ?? -1}`);
}
