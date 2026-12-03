// corpus: reject/r601-a-called-lambda-also-passes-as-an-argument
// purpose: A const lambda also goes to a function argument.
// exercises: lambda, capture
// questions: compiler.md §387 rules 2, 7 and 7a, collisions.md C5
// tsc: accepts
// expected-error: S009 at line 11, lambda captures `n`, which the function assigns at line 11; write the lambda directly as the callback of a built-in such as `forEach`, use a `const` lambda that the function only calls, copy `n` into a `const`, or keep the value in a class field

function keep(cb:()=>void):void {}
export function main():void {
  let n:i32=0;
  const bump=():void=>{n++;};
  bump(); keep(bump);
}
