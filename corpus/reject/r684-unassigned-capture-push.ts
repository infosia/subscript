// corpus: reject/r684-unassigned-capture-push
// purpose: Reject a capturing function local at push.
// exercises: lambda, capture, assignment
// questions: compiler.md §431
// tsc: accepts
// pin: S009; control that the analysis still rejects.
// expected-error: S009 at line 12
class H {
 n: i32 = 1; g: () => i32 = (): i32 => 0;
 test(): void {
 let f: () => i32; f = (): i32 => this.n;
 const a: (() => i32)[] = []; a.push(f);
 }
}
export function main(): void {}
