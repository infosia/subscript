// corpus: accept/a573-optional-alias-suspension
// purpose: Optional aliases preserve absence across suspension.
// exercises: optional-parameter, alias, async, generator
// questions: compiler.md §429 rules 1-3
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
async function later(a?: A): Promise<string> { await Promise.resolve(1); return a === undefined ? "U" : a; }
function* values(a?: A): Generator<string> { yield "start"; yield a === undefined ? "U" : a; }
async function inferred<T>(v: T, a?: A): Promise<string> { await Promise.resolve(1); return a === undefined ? "U" : a; }
function* inferredValues<T>(v: T, a?: A): Generator<string> { yield a === undefined ? "U" : a; }
export async function main(): Promise<void> {
    print(await later()); print(await later("y"));
    for (const v of values()) { print(v); }
    for (const v of values("y")) { print(v); }
    print(await inferred(1, undefined));
    for (const v of inferredValues(1, undefined)) { print(v); }
}
