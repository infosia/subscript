// corpus: reject/r670-switch-nullable-class
// purpose: Reject a nullable class switch discriminant.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: accepts
// node: exits without output; main does not call the rejected function.
// expected-error: S100 at line 9
class C {}
function f(a: C | null): void { switch(a) { case null: break; } }
export function main(): void {}
