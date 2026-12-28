// corpus: reject/r683-unassigned-capture-return
// purpose: Reject a capturing function local at return.
// exercises: lambda, capture, assignment
// questions: compiler.md §431
// tsc: accepts
// pin: S009; control that the analysis still rejects.
// expected-error: S009 at line 12
class H {
 n: i32 = 1; g: () => i32 = (): i32 => 0;
 test(): () => i32 {
 let f: () => i32; f = (): i32 => this.n;
 return f;
 }
}
export function main(): void {}
