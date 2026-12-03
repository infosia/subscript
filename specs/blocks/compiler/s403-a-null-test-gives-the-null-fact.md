<!-- §403 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 403. A null test gives the null fact

*(Added 2026-12-04.)* Origin: `specs/tracking/backlog.md` item 55
(§384.6 item 4).

Problem, measured at `ae9c2bc4` with `tsc` 5.9.2. The prelude is
`class A { x: i32 = 7; }`, `class H { a: A | null = null; }`,
`function mk(): A | null`, and `function fill(h: H): void`, which
stores a new `A` to `h.a`.

| Statements in `main` | This checker | `tsc` |
|---|---|---|
| `let v = mk(); if (v !== null) { return; } if (v !== null) { print(v.x); }` | accepts | TS2339 |
| the same, then a lambda `() => v !== null ? v.x : 0` | accepts | TS2339 |
| `if (v === null) { if (v !== null) { print(v.x); } }` | accepts | TS2339 |
| `while (v !== null) { v = mk(); } if (v !== null) { print(v.x); }` | accepts | TS2339 |
| `h.a = mk(); if (h.a !== null) { return; } fill(h); if (h.a !== null) { print(h.a.x); }` | accepts | TS2339 |
| `if (v !== null) { return; } v = new A(); print(v.x);` | accepts | accepts |
| `if (v === null) { print("n"); } else { print(v.x); }` | accepts | accepts |

1. **`tsc` narrows a place to `null` where a test shows it is `null`**:
   the branch of `x === null`, the other branch of `x !== null`, and the
   exit of `while (x !== null)`. A later test `x !== null` then gives
   `never`, and a member read is TS2339.
2. **This checker makes the null fact only at a store of `null`**
   (§378), so a test gives no null fact. The first five rows break
   design invariant 5. The run is correct: each read is under a test.

### 403.1 Rules

1. **A null test gives the null fact of §378 to its place** where the
   test shows the place is `null`: the branch of `p === null` (and
   `p == null`), the other branch of `p !== null` (and `p != null`),
   the code after an `if` whose other branch cannot complete, and the
   exit of a loop whose condition is `p !== null`. The place is each
   place of §378 rule 1.
2. **The fact has each rule of §378**: a store ends it, a call ends a
   fact of a field path where §378 says so, and a later test with it
   is §378 rule 8 (§395 and §402 hold).
3. **The line of the fact is the line of the test** in the message.
3a. **The null fact carries its source**: a store of `null` or a test,
    with the line (`FactKind::Null`, `NullPlace`, and the inferred null
    of a binding, §398 rule 1). A copy and a join keep the source of the
    fact that they keep; a join of two sources keeps one of them. The
    message names the source: for a store, the store and the form
    `null as T | null` in it; for a test, the test and a form that works
    there (a type annotation on the binding, or a read before the
    test).

### 403.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 2 is
   accepted.
2. **Reject entries** with their measured `tsc` header: the first five
   rows.
3. **An accept entry**, `corpus/accept/a548-a-null-test-gives-the-null-fact.ts`,
   `js-comparable: yes`: the last two rows and a store after the test;
   the golden checked by hand and against `node`.
4. Unit tests, each with a control of the same shape: each test form of
   rule 1, a local, a field path, a global; rule 2 (a store ends the
   fact). Each rejection asserts its code and line.
5. Each other accept entry keeps its golden; the corpus and the
   examples give the output of the pin except the new entries.
6. `tools/gate.sh full` passes.

### 403.3 Sections this one amends

- §378 (a source of the null fact); §384.6 item 4 closes.
