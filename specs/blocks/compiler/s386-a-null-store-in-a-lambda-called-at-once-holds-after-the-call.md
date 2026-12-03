<!-- §386 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 386. A null store in a lambda called at once holds after the call

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 55
(§378.4, the first item) and a review of the backlog at
`2b1d3b01`.

Problem, measured at `eaf89a3a` with `tsc` 5.9.2 (`class A { x: i32
= 1; }`, `class H { a: A | null = null; }`, `mk()` returns `A |
null`, a module `let g: A | null`). Each program is a function body
with the read `h.a !== null ? h.a.x : 0` after the call, or the
same read of the named place.

| The call | This checker | `tsc` |
|---|---|---|
| `((): void => { h.a = null; })();` | accepts | TS2339 |
| `((): void => { g = null; })();` | accepts | TS2339 |
| `((): void => { a = null; })();` for a local `a` | accepts | TS2339 |
| `const r: i32 = ((): i32 => { h.a = null; return 1; })();` | accepts | TS2339 |
| `((): void => { ((): void => { h.a = null; })(); })();` | accepts | TS2339 |
| `((): void => { if (c) { h.a = null; } })();` | accepts | accepts |
| `((): void => { if (c) { return; } h.a = null; })();` | accepts | accepts |
| `((): void => { h.a = null; h.a = mk(); })();` | accepts | accepts |
| `((): void => { try { h.a = null; } catch (e) { } })();` | accepts | accepts |
| `((p: H): void => { p.a = null; })(h);` | accepts | accepts |
| `xs.forEach((x: i32): void => { h.a = null; });` | accepts | accepts |
| `await (async (): Promise<void> => { h.a = null; })();` | accepts | accepts |

1. **The first five rows break design invariant 5.** For `tsc` a
   lambda that the program calls at once is in the flow of its
   function. §378 rule 6 has two of the three parts: the body
   starts with the null facts, and a store in the body ends a fact.
   The third part is missing: a fact that the body makes.
2. **The fact holds after the call if it holds at each normal exit
   of the body**: the end of the body and each `return`. The sixth
   to the ninth row show the join.
3. **A place of the lambda itself gives no fact to the caller**: a
   parameter and a local of the body (the tenth row).
4. **The rule is for a sync lambda called at once only** (the last
   two rows).

### 386.1 Rules

1. **After a call of a sync lambda that the program calls at once,
   a place has the null fact if the fact holds at each normal exit
   of the body**: the end of the body and each `return` of the
   body. An exit by a `throw` is not a normal exit. If a `return`
   of the body is in a `try` statement that has a `finally`, the
   body gives no fact: the flow has no edge for a `return` through
   a finalizer, and a store in the `finally` can end or make the
   fact after the `return`. *(Amended by §397.)* The end of an
   expression body is a normal exit, and a `return` through a
   `finally` has the facts at the end of the finalizer.
2. **The rule holds for each place of §378 rule 1 that the caller
   can name**: a local of an enclosing function, a field path with
   such a root or with the root `this`, a module global, and a
   static field. A place with the root of a parameter or of a local
   of the lambda gives no fact.
3. **The line of the fact is the line of the store in the body**
   (§378 rule 9).
4. **The other parts of §378 rule 6 do not change**: the body
   starts with each null fact, and a store in the body ends a fact
   after the call.
5. **A lambda in a lambda called at once**: rule 1 holds at each
   level.
6. **Each other lambda gives no null fact to its caller**: a
   callback of a built-in, an async arrow, and a lambda that the
   program calls later.
7. **The rule holds at the top level of a module** (§379).
8. **No lowering changes.**

### 386.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 2
   is accepted.
2. **Reject entries**, each with its measured `tsc` header
   (TS2339): `r598`, the first row; `r599`, the fourth row.
3. Unit tests in `compiler/tests/null_fact_of_a_place.rs`, with the
   `tsc` 5.9.2 result of each row as data and a control for each:
   the twelve rows; each place kind of rule 2; a body with two
   `return` statements where one path has no store (no fact) and
   where each path has the store (the fact); a body that ends with
   a `throw` after the store; a lambda of two levels; the top level
   of a module; the row `res-lambda-stores-null` changes to
   rejected. The round runs `tsc` on each row. If a row is accepted
   here and rejected by `tsc`, the round reports it; a row that
   needs a flow that the checker does not have is a residual with
   its reason.
4. Each accept entry of the corpus and each example keeps its
   `check` result and its golden. The LIR text snapshot does not
   move. An accept entry that changes to rejected is reported with
   its program and its `tsc` result, and the round stops.
5. `tools/gate.sh full` passes.

### 386.3 Sections this one amends

- §378 rule 6, and §378.4, the first item, closes.

### 386.4 Not in this section

- A non-null fact that the body makes (`((): void => { h.a = new
  A(); })(); h.a.x`). `tsc` accepts the read, and the checker
  rejects it.
- A body that ends with a `throw`: `tsc` reads the code after the
  call in its own way (TS18047 in one measured program).
- *(Closed by §397, 2026-12-03.)* A `return` in a `try` with a `finally` (rule 1): `try { return; }
  finally { h.a = null; }` in the body is accepted, and `tsc` gives
  TS2339. The flow needs an edge for a `return` through a
  finalizer.
- *(Closed by §397, 2026-12-03.)* A lambda with an expression body (`((): A | null => (h.a =
  null))();`): the body gives no fact, and `tsc` gives TS2339.
- A fact of an outer place at an exit where a block of the lambda
  declares the name of its root: the exit gives no fact.
- A fact that the call makes in an operand of `&&`, for a later
  operand of the same chain.

### 386.5 Phase Review

Form.

- Each lambda frame has a record of the null facts at its normal
  exits (`NullExits`, `compiler/src/check/null_exits.rs`). Each
  `return` and the end of the body give their facts to it, and the
  record holds the facts that each exit has. A place with a root
  that the lambda declares is not in the record.
- The frame counts the `try` statements with a `finally` that hold
  the current point. A `return` at a count above zero stops the
  record: the lambda gives no fact. A nested lambda has a count of
  its own.
- After a sync lambda called at once, the caller ends the facts
  that the body stores to, and then takes the facts of the record
  (`compiler/src/check/expr/lambda.rs`).

Measured.

| Item | Result |
|---|---|
| `r598` and `r599` at the contract pin | Accepted |
| `r598` and `r599` after | S011 with the line of the store in the body; `tsc` 5.9.2 gives TS2339 |
| `tsc` 5.9.2 on the 49 rows of the test file | Equal to the recorded column |
| Rows that the checker accepts and `tsc` rejects | Two, each in §386.4: a store in a `finally` after a `return`, and a body that ends with a `throw` |
| Rows that changed from accepted to rejected | Two: a callback in a lambda called at once that writes the local (the residual row of §378.4), and one row of the §374 test. `tsc` gives TS2339 for each |
| The review: about 150 programs against the pin and `tsc` | No usual program that `tsc` and the pin accept is rejected |
| The join against `tsc`: an `if` with one arm and with two, a `switch` with and with no default, a loop with zero turns, a `return` before and after the store, a `throw`, a `try` with a `catch`, eight forms of a shadowed name | Equal for each |
| `check` of 1,316 files of the corpus and the examples, against the pin | Differences: `r598` and `r599` only |
| The LIR text snapshot and each golden | Not moved |
| `compiler/tests/null_fact_of_a_place.rs` | 15 tests, 232 checker calls, 0.19 s |

The rounds ran on codex. Two rounds stopped: the flow has no edge
for a `return` through a finalizer (rule 1 has the exception now),
and a row of an existing test changed to the result of `tsc`.

Phase Review (a subagent with no context): no CRITICAL, no MAJOR,
6 MINOR, open (§386.6).

`tools/gate.sh full` on the tree before this record:

```text
gate full de1bc4c59f5e1351412dd86b5e6c02b18126fd1c dirty:12 debug 4497/0/10 release 4474/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 386.6 Open

1. *(contrived)* A store of null in a default value of a parameter
   of the lambda gives a fact. A call of a function value passes
   each argument, so the default does not run. `tsc` accepts the
   read.
2. *(Closed by §394, 2026-12-03.)* A store in an operand of `??`, of an optional call, and of
   `&&=`, `||=`, and `??=` gives a fact with no join, also with no
   lambda. `tsc` accepts the read. Older than this section; the
   lambda called at once reaches it now.
3. A body with two stores of null has the line of the first in the
   message.
4. The controls of the accepted rows of the test are forms with
   `null as`; the rejected form of the same shape is in another
   row.
5. The items of §386.4.
