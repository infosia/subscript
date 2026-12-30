// corpus: reject/r732-method-writes-value-temporary
// purpose: Reject discarded calls that write an unheld value receiver.
// exercises: value-struct, method, lambda, conditional, nested-field
// questions: compiler.md §444, C2
// tsc: accepts
// expected-error: S100, `V.bump` writes `this` at
@ValueType
class W { n: i32 = 0; inc(): void { this.n++; } }
@ValueType
class V {
    x: i32 = 0;
    w: W = new W();
    bump(): void { this.x++; }
    bumped(): i32 { this.x++; return this.x; }
    deep(): void { this.w.n = 9; }
    via(): void { this.bump(); }
    normalize(): void { this.x = Math.sqrt(4) as i32; }
    lam(): void { const f = (): void => { this.x++; }; }
}
class H { v: V = new V(); getv(): V { return this.v; } }
export function main(): void {
    const h = new H();
    const d = new V();
    const c: boolean = h.v.x === 0;
    h.getv().bump();
    (c ? h.v : d).bump();
    h.getv().bumped();
    const f = (): void => h.getv().bump();
    f();
    h.getv().deep();
    h.getv().via();
    h.getv().lam();
    h.getv().w.inc();
    h.getv().normalize();
    print(`${h.v.x}`);
}
