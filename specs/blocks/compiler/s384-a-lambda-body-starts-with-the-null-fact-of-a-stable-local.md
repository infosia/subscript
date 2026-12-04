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

### 384.5 Phase Review

Form.

- The entry filter of a lambda keeps a null fact of a local if
  `Local::keeps_fact_at` holds for the binding that the name has at
  the lambda (`compiler/src/check/expr/lambda.rs`). The filter runs
  before the parameters of the lambda are declared, so the name is
  the outer binding; a parameter or a declaration of the lambda
  with that name hides the fact.
- A null fact of a place that is not a local goes only into a
  lambda that the program calls at once, as before.

Measured.

| Item | Result |
|---|---|
| `r594` and `r595` at the contract pin | Accepted |
| `r594` and `r595` after | S011 with the message of §378 rule 9; `tsc` 5.9.2 gives TS2339 |
| `tsc` 5.9.2 on the 34 new rows of the test file | Equal to the recorded column |
| The review: 117 programs with a nullable local and a lambda, against the pin and `tsc` | No program that `tsc` and the pin accept is rejected at a member use. Each new rejection at a member use is TS2339 in `tsc` |
| A callback that writes the local (a search for a best value), a value stored in a branch, a `switch`, a `try`, or a loop before the lambda, a shadowed name, a default of null | Accepted, as at the pin |
| A lambda called at once | The result of the pin |
| `check` of 1,311 files of the corpus and the examples, against the pin | Differences: `r594` and `r595` only |
| The LIR text snapshot and each golden | Not moved |
| `compiler/tests/null_fact_of_a_place.rs` | 13 tests, 182 checker calls, 0.14 s |

The round ran on codex. Phase Review (a subagent with no context):
no CRITICAL, no MAJOR, 3 MINOR, open (§384.6).

`tools/gate.sh full` on the tree before this record:

```text
gate full efd9f81973163d503e5430c30132496caccc132c dirty:8 debug 4490/0/10 release 4467/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 384.6 Open

1. *(contrived)* An argument, a comparison, and a copy of the local
   in the lambda are S011, and `tsc` accepts each (§378 rule 8).
   The branch that holds the read cannot run.
2. *(contrived)* A program with `v ||= new A();` is S100 and has a
   second S011 in the lambda.
3. Texts: the purpose line of `r595` is that of `r594`; one line of
   the tutorial has no line break; two rows of the test have two
   spaces; the controls of the two return rows have the shape of a
   member read.
4. *(Closed by §403, 2026-12-04, for the null of a test; a loop that stores only null is accepted by `tsc` too.)* Forms that the checker accepts and `tsc` rejects, older than
   this section: a lambda after a loop whose body stores only null,
   and a null that comes from a test (`if (v !== null) { return; }`
   and then a lambda). The same holds with no lambda.
5. The item of §384.4.
