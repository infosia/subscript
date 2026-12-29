// corpus: accept/a629-nested-lambda-default
// purpose: Check an outer capture through a nested unannotated default.
// exercises: lambda, parameter-default, capture
// questions: compiler.md §443
// tsc: accepts; js-comparable: yes
export function main(): void { const k = "q"; const f = (): string => { const L = (a: string, b = k): string => a + b; return L("p"); }; print(f()); argument(); }

function wrap(s: string): string { return "<" + s + ">"; }
function argument(): void {
    const k = "out";
    const f = (): void => {
        const L = (a: string, b = wrap(k)): string => a + b;
        for (const k of ["x", "y"]) { print(L(k)); }
    };
    f();
}
