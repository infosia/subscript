<!-- §383 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 383. A return of a place with the two facts is accepted

*(Added 2026-12-02.)* Origin: `specs/tracking/backlog.md` item 57
(§378.4, the fourth item) and a review of the backlog at
`2b1d3b01`.

Problem, measured at `8a40397b` with `tsc` 5.9.2 (`class A { x: i32
= 1; }`, `mk()` returns `A | null`). Each program is the body of a
method of `class S { a: A | null = null; fill(): void { this.a =
mk(); } }` after `this.a = null; this.fill();`.

| Program | Result type | This checker | `tsc` |
|---|---|---|---|
| `if (this.a !== null) { return this.a; } return null;` | `A \| null` | S011 | accepts |
| `if (this.a !== null) { return this.a; } return new A();` | `A` | S011 | accepts |
| `if (this.a === null) { return null; } return this.a;` | `A \| null` | S011 | accepts |
| `if (this.a !== null) { return (this.a); } …` | `A \| null` | S011 | accepts |
| The first row for a module global and for a local with a store in a callback | `A \| null` | S011 | accepts |
| `if (this.a !== null) { return this.a; } return "";` | `string` | S011 and S100 | accepts |
| `if (this.a !== null) { return this.a.x; } return 0;` | `i32` | S011 | TS2339 |
| `if (this.a !== null) { return c ? this.a : null; } …` | `A \| null` | S011 | accepts |
| `if (this.a !== null) { return this.a === o; } …` | `boolean` | S011 | accepts |
| `if (this.a !== null) { return use(this.a); } …` | `i32` | S011 | accepts |
| `return this.a;` with no test | `A \| null` | accepts | accepts |

1. **The first five rows are a usual method**: it stores null,
   calls a method that fills the field, and returns the field if it
   has a value. §378 rule 8 rejects each read of a place that has
   the null fact and a non-null fact together.
2. **The value at the return is the value of the field.** The test
   passed, so the value is not null, and its type is the narrowed
   type. For `tsc` the type is `never`, and `never` fits each
   result type.
3. **A return gives the value to no binding of the function.** The
   class of §374 rule 17 that `tsc` rejects is a use that needs the
   type: a member read, a call, an iteration, an index store, and a
   copy that a later member use reads. A return operand is none of
   them.
4. **The sixth row has a wrong value for the checker**: an `A` in a
   place of a `string`. It stays rejected.

### 383.1 Rules

1. **A read of a place that has the null fact and a non-null fact
   together is accepted where the read is the operand of a
   `return`**: the whole operand, also in parentheses, and the
   whole expression body of a lambda that declares its result
   type. If the function has no declared result type, the read
   keeps §378 rule 8: the result would take the narrowed type, and
   a later member use of the result is a use that `tsc` rejects.
   The facts of a lambda body
   are those of §372, §376, and §378 rule 6: a body has the two
   facts of a field only after a test in the body.
2. **The operand has the narrowed type of the place.** Rule 1
   applies only if that type fits the result type of the function.
   If it does not fit, the read keeps §378 rule 8 and its
   diagnostic, with the class of a form that `tsc` accepts: `tsc`
   accepts the return, because `never` fits each type.
3. **Each other read keeps §378 rule 8**: a member read, a callee,
   an optional chain, an operand of an operator or of a
   conditional, an argument, a copy, and an element.
4. **The rule holds for each place of §378 rule 1**: a local, a
   field path, a module global, and a static field.
5. **No lowering changes.**

### 383.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected with S011 at each return.
2. **An accept entry**,
   `corpus/accept/a535-a-return-of-a-field-after-a-null-store-and-a-fill.ts`,
   `js-comparable: yes`: the first five rows, each with output for
   a fill that stores a value and for a fill that stores null; a
   lambda called at once with a block body that has the test and
   the return. The golden is checked by hand. `tsc` accepts the
   entry.
3. **Reject entries**, each with its measured `tsc` header:
   - `r593`: the sixth row (the diagnostic of §378 rule 9 first;
     `tsc` accepts). The pin gives the same first diagnostic: the
     entry is a guard of rule 2.
   - The entries `r586` to `r590` keep their result.
4. Unit tests in `compiler/tests/null_fact_of_a_place.rs`, with the
   `tsc` 5.9.2 result of each row as data and a control for each:
   the eleven rows; each place kind of rule 4; rule 2 with the
   class of its first diagnostic; each read of rule 3 in a `return`
   statement (`return this.a.x;`, `return this.a === o;`, `return
   use(this.a);`, `return c ? this.a : null;`, `return [this.a];`)
   stays rejected with its class. The rows `r8-return`,
   `r8-global-return`, and `res-dead-branch` change to accepted. The
   return row of the §374 test changes to accepted too. The witness
   and the example of the site of §378 rule 9 show a read that
   stays rejected (an argument).
   The round runs `tsc` on each changed and each new row. If a row
   is accepted here and rejected by `tsc`, the round stops and
   reports it.
5. Each accept entry of the corpus and each example keeps its
   `check` result and its golden. The LIR text snapshot does not
   move.
6. `tools/gate.sh full` passes.

### 383.3 Sections this one amends

- §378 rule 8 and §374 rule 17: rule 1.
- §378.4, the fourth item, closes for a return.

### 383.4 Not in this section

- *(Closed by §395, 2026-12-03.)* A comparison and an argument (`return this.a === o;`,
  `use(this.a)`). `tsc` accepts each. An argument of a generic
  function gives its type to the result, so it is not a use with
  no later read.
- An operand of a conditional in a return.

### 383.5 Phase Review

Form.

- The mark of a typed use has a kind for the whole operand of a
  `return` (`TypedUse::Return`). `check_return` and the expression
  body of a lambda set it for the span of the operand.
- The one function of §378 rule 8 accepts that kind if the function
  declares its result type and the place fits it. The fit is the
  first step of the return check (`place_value`), not a second
  rule. A lambda reads its own result type; an async function reads
  the inner type.
- The witness and the example of the site `NullFactRead` show an
  argument.

Measured.

| Item | Result |
|---|---|
| `a535` at the contract pin | S011 at each of the 7 returns |
| `a535` after | 14 lines, equal to `node` 24.22.1 and in the development and the ship tier; correct by hand; `tsc` accepts |
| `r593` | S011 first, then S100, at the pin and after; `tsc` accepts. The entry is a guard of rule 2 |
| `tsc` 5.9.2 on the 42 changed and new rows of the tests | Equal to the recorded column |
| The review: a call, a store, an `await` between the test and the return | The result of the pin |
| The review: `try { return this.a; } finally { this.a = null; }`, a loop, an async function, a getter, a generic method, each place kind | Accepted; the output is that of `node` in each tier |
| The review: `?? o`, a conditional, an array literal, a comparison, an argument, a cast, a member read in a return | Rejected, as at the pin |
| `check` of 1,309 files of the corpus and the examples, against the pin | Differences: `a535`, and the witness text in `r593` |
| The LIR text snapshot and each golden | Not moved |
| `compiler/tests/null_fact_of_a_place.rs` | 146 checker calls, 0.15 s |

The rounds ran on codex. Two rounds stopped at a fault of the
contract: an acceptance form that no program reaches (a lambda with
an expression body has no fact of a field), and a diagnostic with
no divergence for a program that `tsc` accepts (the first form of
rule 2).

Phase Review (a subagent with no context): no CRITICAL, no MAJOR,
3 MINOR, fixed.

- An expression body of a lambda with no declared result type was
  accepted: the result type was the error type, and each value fits
  it. `const r = (() => a)(); r.x` is TS2339 in `tsc`. Rule 1 has
  the condition of a declared result type.
- The cost lines of the test file; one sentence of the tutorial.
- The change after the review is one condition with its rows. It
  has no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full 88f1c68db67973e0242bb5eaa85a52c4b91ca704 dirty:14 debug 4489/0/10 release 4466/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 383.6 Open

1. The items of §383.4.
2. Forms that `tsc` accepts and that stay rejected, older than this
   section: a return after a call between the test and the return
   with a non-null result type (C17), `return this.a!;`, and a
   return in a `void` function.
3. An async lambda called at once with no declared result type and
   a body that reads a place with the null fact is accepted, and
   `tsc` gives TS2339. Older than this section (§379.4, the second
   item).
