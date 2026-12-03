<!-- §398 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 398. A cursor that `tsc` types as `null`

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 55
(§387.6 item 1) and the backlog review at `b718da2f` (rank 5).

Problem, measured at `347f01fe` with `tsc` 5.9.2. The prelude is
`class N { v: i32 = 1; next: N | null = null; }`, and in `main`:
`let head: N | null = null;`, a lambda
`push` that stores a new `N` to `head`, and `push();`. `tsc` does not
see the store in `push`, so it types `head` as `null` after the
declaration.

| Statements after `push();` | This checker | `tsc` |
|---|---|---|
| `let cur = head; while (cur !== null) { print(cur.v); cur = cur.next; }` | accepts | TS2339 |
| `let cur: N \| null = head; while (…) { … cur = cur.next; }` | accepts | TS2339 |
| `let cur = head; const o = new N(); while (cur !== null) { print(cur.v); cur = o.next; }` | accepts | TS2322, TS2339 |
| `let cur = head; cur = new N(); print(cur.v);` | accepts | TS2322, TS18047 |
| `let cur = head; if (cur !== null) { print(cur.v); }` | S011 | TS2339 |
| `let cur = head; while (cur !== null) { print(cur.v); break; }` | S011 | TS2339 |
| `let cur = head; if (cur === null) { print("empty"); }` | accepts | accepts |
| `let cur = head; cur = null;` | accepts | accepts |
| `let cur: N \| null = head; cur = new N(); print(cur.v);` | accepts | accepts |
| `let cur = mk(); while (cur !== null) { …; cur = cur.next; }` with `mk(): N \| null` | accepts | accepts |

1. **`tsc` infers the type of a `let` with no annotation from the
   narrowed type of its initializer.** After the store of `null` that
   `tsc` sees, that type is `null`. A later store of a value whose
   type is not `null` is TS2322.
2. **A member read of a value whose `tsc` type is `never` has the type
   `never` too** (an error type), and a store of it adds nothing to the
   type of the target. So at the head of the loop, `cur` keeps the
   type `null`, and in the body `cur.v` is TS2339.
3. **This checker infers `N | null` and copies the null fact** (§378),
   and a store in the loop removes the fact at the head of the loop.
   The first four rows break design invariant 5.

### 398.1 Rules

1. **A `let` with no type annotation whose initializer is a read of a
   place with the null fact (§378) has the `tsc` type `null`.** A store
   to it of a value whose type is not `null` is rejected (S011, with
   the form: a type annotation on the binding, or `null as T | null`
   in the first store). A store of `null` is accepted.
2. **A read of a place that has the null fact and a non-null fact
   together (§378 rule 8) gives a value of the `tsc` type `never`**, and
   so does a member read of such a value. A store of such a value to a
   place does not remove the null fact of the place.
3. **The facts at the head of a loop are a fixed point** that starts
   from the facts at the entry: a store in the body removes a null fact
   at the head only if it removes it under the facts of the head.
3a. **The store summary of a loop carries the root of each stored
    value** (`NarrowingEffects`, `compiler/src/hir/effects.rs`): if
    the value is a read of a place or a member path of a place (`cur`,
    `cur.next`, `this.cur.next`), the summary keeps that path. The
    fixed point of rule 3 is computed on the summary, with no second
    check of the body: start with the places that have the null fact
    at the entry (a local, a global, a field path such as `this.cur`
    or `l.cur`); a store to a place `Q` removes `Q` unless a prefix of
    its value path (the path itself included) is still in the set;
    repeat until the set does not change. The computation is a work
    list with an index from each place to the stores whose value path
    has it as a prefix, so its time is linear in the stores and the
    places. The places in the final set keep the null fact at the
    head. A store whose value has no root (a call, a literal, an
    operator) removes its target, as today.
4. **Each other rule of §378 holds.** A binding with a type annotation
   keeps its declared type; rule 1 does not apply to it.

### 398.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 2 is
   accepted.
2. **Reject entries** with their measured `tsc` header: the first four
   rows.
3. **An accept entry**, `corpus/accept/a544-a-cursor-that-tsc-types-as-null.ts`,
   `js-comparable: yes`: the last four rows, run; the golden checked by
   hand and against `node`.
4. Unit tests, each with a control of the same shape: rule 1 (a store
   of a value, a store of `null`, an annotated binding); rule 2 (a
   store of a member read, of a copy); rule 3 (a store of another value
   in the loop, accepted); rule 3a with a field cursor (`this.cur`,
   `l.cur`) and with a chain that needs two passes (each with a
   control that one pass gets wrong); each rejection asserts its code
   and line.
4a. A test of the cost: a loop with a chain of 1,000 copies checks in
    time linear in the chain (compare 500 and 1,000).
5. The test row `linked_list_null_copy_residual` of
   `compiler/tests/called_lambda.rs` changes to a rejection.
6. Each other accept entry keeps its golden; each example checks.
7. `tools/gate.sh full` passes.

### 398.3 Sections this one amends

- §378 (the copy of the null fact and the loop head), §387.6 item 1.
