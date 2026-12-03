<!-- §401 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 401. A null store in a `try` with a `finally` holds after the statement

*(Added 2026-12-04.)* Origin: `specs/tracking/backlog.md` item 66
(§397.5 item 1).

Problem, measured at `caacbd16` with `tsc` 5.9.2. The prelude is
`class A { x: i32 = 7; }` and `class H { a: A | null = new A(); }`. Each
statement comes before `return h.a !== null ? h.a.x : 0;`.

| Statement | This checker | `tsc` |
|---|---|---|
| `try { h.a = null; } finally { print("f"); }` | accepts | TS2339 |
| `try { if (c) { return 0; } h.a = null; } finally { print("f"); }` | accepts | TS2339 |
| the same with a local `let v: A \| null` | accepts | TS2339 |
| `try { h.a = null; } catch (e) { h.a = null; }` | S011 | TS2339 |
| `try { print("t"); } finally { h.a = null; }` | S011 | TS2339 |
| `try { h.a = null; } catch (e) { print("e"); } finally { print("f"); }` | accepts | accepts |
| `try { h.a = null; } finally { h.a = new A(); }` | accepts | accepts |
| `try { if (c) { h.a = null; } } finally { print("f"); }` | accepts | accepts |

1. **The statement completes normally only through the normal end of
   the `try` block or of a `catch` block, then the finalizer.**
2. **The checker gives the code after the statement the facts at the
   end of the finalizer**, and checks the finalizer from the facts
   before the `try` with the store effects of its body (an exception
   can leave the `try` at each point). A store effect ends a fact and
   gives no null fact, so a null store in the `try` block is lost.
   The first three rows break design invariant 5.

### 401.1 Rules

1. **The facts after a `try` statement with a `finally` are the join of
   its normal completions**: the facts at the normal end of the `try`
   block and of each `catch` block, each followed by the effects of the
   finalizer (its stores, its calls, and the facts it makes).
1a. **The finalizer is checked one time; the form has no second
    pass.** The effects of the finalizer on a normal end are its effect
    summary, the one that a jump edge through the finalizer already
    uses (`body_narrowing_effects` and `apply_narrowing_effects`): each
    fact that the finalizer can end is removed. The facts after the
    statement are the join, over the normal ends, of each end with that
    summary applied, together with each fact at the end of the one
    check of the finalizer (a fact that the finalizer makes from a
    weaker entry holds from each stronger entry). The cost is linear in
    the nesting of finalizers, and no state of a second check (a loop
    assumption, a note of an edge) can remain.
2. **The finalizer keeps its own check** with the facts of each edge
   that can enter it (§397 rule 2a), so a read in the finalizer has the
   facts of the exceptional entry too.
3. **A `try` block or a `catch` block that cannot complete normally**
   (it ends with a `return`, a `throw`, a `break`, or a `continue` on
   each path) gives no completion to the join.
4. **No lowering changes.**

### 401.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 2 is
   accepted.
2. **Reject entries** with their measured `tsc` header: the first three
   rows.
3. **An accept entry**, `corpus/accept/a546-a-null-store-in-a-try-with-a-finally.ts`,
   `js-comparable: yes`: the last three rows, each run with each path;
   the golden checked by hand and against `node`.
4a. A test of a loop in a finalizer, in a loop that the checker checks
    again (a program that the pin and `tsc` accept), and a test of the
    cost: finalizers nested to depth 8 check in time linear in the
    depth (compare depth 4 and 8).
4. Unit tests, each with a control of the same shape: rule 1 for a
   field, a local, and a global; a `catch` that does not store; a
   finalizer that stores a non-null value; a finalizer that calls a
   function that ends a fact; rule 3 with a `try` block that returns
   on each path. Each rejection asserts its code and line.
5. Each other accept entry keeps its golden; the corpus and the
   examples give the output of the pin except the new entries.
6. `tools/gate.sh full` passes.

### 401.3 Sections this one amends

- §378 and §397: the facts after a `try` with a `finally`.
