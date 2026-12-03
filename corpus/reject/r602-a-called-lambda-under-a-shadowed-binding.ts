// corpus: reject/r602-a-called-lambda-under-a-shadowed-binding
// purpose: A call writes a binding under a shadowed name.
// exercises: lambda, capture
// questions: compiler.md §387 rules 2, 7 and 7a, collisions.md C5
// tsc: accepts
// expected-error: S009 at line 11, call writes outer binding `n`, but an inner declaration at line 11 hides it; use another name for the inner declaration

export function main():void {
  let n:i32=0;
  const bump=():void=>{n++;};
  {let n:i32=1; bump(); print(`${n}`);}
}
