// corpus: reject/r600-a-called-lambda-ends-a-null-test
// purpose: A call of a called lambda ends the non-null fact.
// exercises: lambda, capture
// questions: compiler.md §387 rules 2, 7 and 7a, collisions.md C5
// tsc: accepts
// expected-error: S011 at line 15, `A | null` may be null here; narrow with a null check first

class A {x:i32=1;}
function mk():A|null{return new A();}
export function main():void {
  let a:A|null=mk();
  const clear=():void=>{a=null;};
  if(a===null){return;}
  clear();
  print(`${a.x}`);
}
