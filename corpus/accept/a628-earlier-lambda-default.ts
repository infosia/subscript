// corpus: accept/a628-earlier-lambda-default
// purpose: Check an unannotated default that calls an earlier lambda.
// exercises: lambda, parameter-default, capture
// questions: compiler.md §443
// tsc: accepts; js-comparable: yes
export function main(): void { const M = (x: string): string => x; const L = (a: string, b = M(a)): string => a + b; print(L("p")); inferred(); chain(); new DefaultBox().run(); }

function inferred(): void {
    const M = (x: string) => x;
    const L = (a: string, b = M(a)): string => a + b;
    print(L("i"));
}
function chain(): void {
    const M = (x: string): string => x;
    const N = (a: string, b = M(a)): string => a + b;
    const L = (a: string, b = N(a)): string => a + b;
    print(L("c"));
}
class DefaultBox {
    get(s: string): string { return s; }
    run(): void {
        const M = (x: string): string => x;
        const L = (a: string, b = M(a)): string => a + b;
        print(L("m"));
    }
}
