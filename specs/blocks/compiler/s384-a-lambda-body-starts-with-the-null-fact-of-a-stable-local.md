<!-- §384 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 384. A lambda body starts with the null fact of a stable local

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 55
(§379.4, the second item) and a review of the backlog at
`2b1d3b01`.

Problem, measured at `e5d6fcd8` with `tsc` 5.9.2 (`class A { x: i32
= 1; }`, `mk()` returns `A | null`). Each program is a function
body. The lambda body is `v !== null ? v.x : 0`.

| Program | This checker | `tsc` |
|---|---|---|
| `let v: A \| null = null; const g = (): i32 => …; return g();` | accepts | TS2339 |
| The same with `const v` | accepts | TS2339 |
| `let v: A \| null = mk(); v = null; const g = (): i32 => …;` | accepts | TS2339 |
| A parameter `p`, `p = null;`, then the lambda | accepts | TS2339 |
| The lambda as an argument of a function, and as an async arrow | accepts | TS2339 |
| The lambda as the callback of `forEach`, with no write of `v` | accepts | TS2339 |
| The callback of `forEach`, and `v = mk();` after the call | accepts | accepts |
| `xs.forEach((x: i32): void => { v = mk(); });` and then the lambda | accepts | accepts |
| `let v: A \| null = null as A \| null;` and then the lambda | accepts | accepts |
| `const g = (): A \| null => v;` | accepts | accepts |

1. **The first six rows break design invariant 5.** §378 rule 7
   starts each function body with no null fact.
2. **`tsc` keeps a fact of a local in a lambda** if no write of the
   local can run after the lambda starts, no function assigns the
   local, and the lambda starts after the statement of the last
   assignment. That is the predicate of §376 rule 9; the seventh
   and the eighth row show its two conditions.
3. **The predicate is in the checker**: the lambda entry calls it
   for a non-null fact (`Local::keeps_fact_at`).

### 384.1 Rules

1. **A lambda body starts with the null fact of a local that the
   lambda captures, if the lambda keeps the facts of that local**
   (§376 rule 9). The rule holds for each lambda form: a `const`
   lambda, an argument, an async arrow, and a staying lambda.
2. **A lambda that the program calls at once keeps §378 rule 6**:
   its body starts with each null fact.
3. **A place that is not a local keeps §378 rule 7**: a field path,
   a module global, and a static field give no null fact to a
   lambda that is not called at once.
4. **The read rule and the message are those of §378 rules 8 and
   9.** The line in the message is the line of the store of null.
5. **No lowering changes.**

### 384.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 3
   is accepted.
2. The accept entries `a531` and `a535` keep their results. No new
   accept entry: the last four rows of the table are unit rows.
3. **Reject entries**, each with its measured `tsc` header
   (TS2339): `r594`, the first row; `r595`, the sixth row.
4. Unit tests in `compiler/tests/null_fact_of_a_place.rs`, with the
   `tsc` 5.9.2 result of each row as data and a control for each:
   the ten rows; a shadowed name in the lambda (no fact of the
   outer local); a lambda in a lambda; a read of a field path and
   of a global in the lambda (rule 3, accepted as today); the
   accepted read positions of §383 in the lambda. The round runs
   `tsc` on each row. If a row is accepted here and rejected by
   `tsc`, the round stops and reports it.
5. Each accept entry of the corpus and each example keeps its
   `check` result and its golden. The LIR text snapshot does not
   move. An accept entry that changes to rejected is reported with
   its program and its `tsc` result, and the round stops.
6. `tools/gate.sh full` passes.

### 384.3 Sections this one amends

- §378 rule 7: rule 1.
- §379.4, the second item, closes for a local.

### 384.4 Not in this section

- A module global and a field in a lambda. `tsc` keeps the fact of
  a global that no code assigns after the lambda; the checker has
  no record of the writes of a global.
