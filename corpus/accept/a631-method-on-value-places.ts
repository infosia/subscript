// corpus: accept/a631-method-on-value-places
// purpose: Keep calls whose results are read and calls on value places.
// exercises: value-struct, method, nullable, array
// questions: compiler.md §444, C2
// tsc: accepts; js-comparable: no C2: Value-class copies differ from JavaScript reference objects.
@ValueType
class V {
    x: i32 = 0;
    y: i32 = 0;
    place(x: i32, y: i32): void { this.x = x; this.y = y; }
    bump(): void { this.x++; }
    bumped(): i32 { this.x++; return this.x; }
    show(): i32 { return this.x; }
    via(): void { this.bump(); }
    copy(): void { const t = this; t.x = 9; }
    pass(): void { take(this); }
    withX(x: i32): V { this.x = x; return this; }
}
function take(v: V): void { const n = v.x; }
class H {
    v: V = new V();
    arr: V[] = [new V()];
    q: V | null = new V();
    getv(): V { return this.v; }
    getq(): V | null { return this.q; }
}
@ValueType
class Rng {
    state: i32 = 7;
    next(): i32 { this.state = (this.state * 31 + 7) % 101; return this.state; }
    scatter(ps: V[]): void { for (let i = 0; i < ps.length; i++) { ps[i].place(this.next(), this.next()); } }
    scan(h: H): void { this.state += 5; const q = h.q; if (q !== null) { q.x = this.state; } }
    loops(h: H): void { this.state += 5; for (const p of [h.q]) { if (p !== null) { p.x = this.state; } } for (const p of [new V()]) { p.x = 0; } }
    fill(a: i32[]): void { for (let i = 0; i < a.length; i++) { this.state = (this.state * 3 + 1) % 97; a[i] = this.state; } }
}
export function main(): void {
    const h = new H();
    const ps: V[] = [new V(), new V()];
    new Rng().scatter(ps);
    print(`${ps[0].x} ${ps[0].y} ${ps[1].x} ${ps[1].y}`);
    new Rng().scan(h);
    if (h.q !== null) { print(`${h.q.x}`); }
    new Rng().loops(h);
    h.getv().show();
    h.getv().copy();
    h.getv().pass();
    const a: i32[] = [0, 0, 0];
    new Rng().fill(a);
    print(`${a[0]} ${a[1]} ${a[2]}`);
    const v = new V();
    v.bump();
    h.v.via();
    h.arr[0].bump();
    h.getq()?.bump();
    const q = h.q;
    if (q !== null) { q.bump(); print(`${q.x}`); }
    print(`${v.x} ${h.v.x} ${h.arr[0].x}`);
    const n = h.getv().bumped();
    print(`${n} ${h.getv().show()}`);
    const b = new V().withX(3).withX(4);
    print(`${b.x}`);
    h.v.copy();
    h.v.pass();
    print(`${h.v.x}`);
}
