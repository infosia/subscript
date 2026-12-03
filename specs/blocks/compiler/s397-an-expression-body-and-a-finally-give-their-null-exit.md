<!-- §397 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 397. An expression body and a `finally` give their null exit

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 55
(§386.4) and the backlog review at `b718da2f` (rank 6).

Problem, measured at `c7dcd9e8` with `tsc` 5.9.2. The prelude is
`class A { x: i32 = 7; }` and `class H { a: A | null = new A(); }`.
Each statement comes before `if (h.a !== null) { return h.a.x; }`.

| Statement | This checker | `tsc` |
|---|---|---|
| `((): A \| null => (h.a = null))();` | accepts | TS2339 |
| `const r = ((): A \| null => (h.a = null))();` | accepts | TS2339 |
| `((): boolean => (h.a = null) === null)();` | accepts | TS2339 |
| `((): i32 => { try { return 1; } finally { h.a = null; } })();` | accepts | TS2339 |
| `((): void => { h.a = null; })();` | S011 | TS2339 |
| `((): A \| null => { return (h.a = null); })();` | S011 | TS2339 |
| `((k: H): A \| null => (k.a = null))(h);` | accepts | accepts |

1. **§386 gives the caller the null fact of a sync lambda called at
   once** if the fact holds at each normal exit of its body.
2. **An expression body has one normal exit**, the end of the
   expression. The checker makes a return for it and does not
   collect its exit, so the body gives no fact. The first three rows
   break design invariant 5.
3. **A `return` in a `try` with a `finally`** leaves through the
   finalizer. The exit of §386 is the flow before the finalizer, so a
   store in the finalizer gives no fact. The fourth row breaks design
   invariant 5.

### 397.1 Rules

1. **The end of an expression body is a normal exit** of §386 rule 1,
   with the facts after the expression.
2. **A `return` that leaves through a `finally` has the facts at the
   end of each finalizer that it runs**, as its exit of §386 rule 1.
   A finalizer that ends in a `return`, a `throw`, or a `break` out
   of the lambda gives its own exit.
2a. **The form records a return edge** as it records a `break` edge
    (`compiler/src/check/exception.rs`): a `return` in a `try` with a
    `finally` carries its facts to the entry of the finalizer. The
    finalizer is checked one time, with the join of each edge that
    enters it (the normal end of the `try` and of each `catch`, and
    each return edge). The exit of such a `return` is the facts at
    the end of the outermost finalizer that it runs. A fact at that
    end holds on each entry edge, so it holds on the return edge.
3. **§386 rules 2 to 8 hold for these exits.** A place of the lambda
   (a parameter, a local) gives no fact to the caller.

### 397.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 2 is
   accepted.
2. **Reject entries** with their measured `tsc` header: the first
   four rows (one entry each, or fewer entries with one read each),
   S011 at the read.
3. **An accept entry**, `corpus/accept/a543-an-expression-body-and-a-finally.ts`,
   `js-comparable: yes`: the last row; a store of a non-null value in
   an expression body and the read after it; a `finally` that stores
   a non-null value; the golden checked by hand and against `node`.
4. Unit tests, each with a control of the same shape: rule 1 in a
   statement, an initializer, and an operand; rule 2 with one and two
   finalizers, and a finalizer that returns; rule 3 with a
   parameter and a shadowed name.
5. Each other accept entry keeps its golden.
6. `tools/gate.sh full` passes.

### 397.3 Sections this one amends

- §386 rule 1 and §386.4 items 3 and 4.
