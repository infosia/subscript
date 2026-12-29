# M94: reads of a defaulted optional descriptor member

Measurement of 2026-12-29 at `c36bc75f` (arm64), `tsc` 5.9.2
with the configuration of the gate. No prototype. Origin:
backlog item 94; the review of §439 (§439.6 item 6).

The class of each program:

```ts
type A = "x" | "y";
@Descriptor class In { k?: i32 = 1; }
@Descriptor class C {
  v?: string = "dv"; n?: i32 = 3; b?: boolean = true;
  al?: A = "x"; f?: f64 = 1.5; inn?: In = {};
  nu?: string | null = null; arr?: i32[] = [1]; req!: i32;
}
const a: C = { req: 1 };
```

`us`, `un`, `ub` take a `string`, an `i32`, a `boolean`. `uo`
takes `s: string = "o"`. 127 programs, one read form each.

## A. Accepted here, rejected by `tsc` (the defect)

| Form | `tsc` |
|---|---|
| `us(a.v)`, `un(a.n)`, `ub(a.b)`, `print(a.v)` | TS2345 |
| `const s: string = a.v`, the same for `i32`, `boolean`, `A`, `In`, `i32[]` | TS2322 |
| `s = a.v` | TS2322 |
| `const s = a.v; us(s)` | TS2345 |
| `(): string => a.v` | TS2322 |
| `[a.v]` as a `string[]` | TS2322 |
| `a.n + 1`, `-a.n`, `a.n < 5`, `a.f + 1.0`, `i < a.n` | TS18048 |
| `a.n += 1`, `a.n++` | TS18048 |
| `xs[a.n]` | TS2538 |
| `a.v.length`, `a.v.toUpperCase()`, `a.inn.k` | TS18048 |
| `a.arr.length`, `a.arr[0]`, `for (const x of a.arr)` | TS18048 |
| `if (a.nu !== null) { us(a.nu); }` | TS2345 |

Each program runs and prints the default.

## B. Accepted by the two

| Form |
|---|
| a template span: `` `${a.v}` ``, also `n`, `b`, `f`, `al` |
| `===` and `!==` with a literal, a local, or the same member of another object; `a.inn === a.inn` |
| a condition: `if (a.b)`, `a.b ? … : …`, `while (a.b && …)`, `if (a.b \|\| …)` |
| `!a.b`, `!!a.b`, `a.b && true`, `a.b \|\| false` in a template |
| `"p" + a.v`, `a.v + "p"` |
| `switch (a.v)`, `switch (a.al)` with and with no `default`, `switch (a.n)` |
| `uo(a.v)`: an argument for a parameter that has a default |
| `{ req: 2, v: a.v }`: the initializer of an optional member |
| `a.v = "w"`, `a.n = 5` |
| `a.nu !== null`, `a.nu ?? "z"` |
| `const s = a.v;` with `s` in a template only |
| `a.req` in each position |

`tsc` gives `a.b && true` the type `boolean | undefined`, so
`const k: boolean = a.b && true` has TS2322 there.

A `switch (a.al)` with a case for each member of the alias and
no `default` passes `tsc` only if nothing needs the `switch` to
end the flow. A function that returns in each case has TS2366;
a local assigned in each case has TS2454 at its read. Measured
with the build of §441 round 1, which accepted the two.

## C. Rejected here, accepted by `tsc`

| Form | Here |
|---|---|
| `a.v ?? "x"`, also for `i32`, `boolean`, `A`, `In`, `i32[]`, in an argument, a declaration, a `return`, a template, a receiver, a `switch` | S100: the left operand is not nullable |
| `a.v ??= "q"` | S100 |
| `a.v!` | S100 |
| `a.v as string` | S100 |
| `a.v === undefined`, `!== undefined`, and a narrowed read after it | S012 |
| `a.v?.length`, `a.inn?.k` | S100 |
| `a.v \|\| "x"`, `if (a.v)`, `a.n ? … : …` | S100: a condition is a `boolean` |
| `a.arr === a.arr`, `"p" + a.n` | S100 (not from the member) |

## D. A `Map.get` result (the `T | undefined` form that exists)

44 programs with `ms.get("k")` in the place of `a.v`. A
`string | undefined` runs in `??`, `?.`, `===`, and `!==`. A
`Map<string, i32>` has S014 for `get`: a scalar has no
`undefined` form. A member read cannot take the type
`i32 | undefined` of this language.

## E. Reads in the repository

Five files of `corpus/` declare 12 defaulted optional members.
Each read of one is in a template or a comparison. No file of
`examples/` declares one.
