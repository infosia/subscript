// corpus: accept/a630-forward-lambda-default
// purpose: Check forward calls and value reads of a lambda with an inferred default.
// exercises: lambda, parameter-default, forward-call
// questions: compiler.md §443
// tsc: accepts; js-comparable: yes
export function main(): void {
    const A = (): i32 => B(1);
    const B = (x: i32, y = 2): i32 => x + y;
    print(`${A()}`);
    const C = (): i32 => { const F = D; return F(1, 3); };
    const D = (x: i32, y = 2): i32 => x + y;
    print(`${C()}`);
}
