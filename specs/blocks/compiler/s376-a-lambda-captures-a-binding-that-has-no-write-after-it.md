<!-- §376 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 376. A lambda captures a binding that has no write after it

*(Added 2026-12-02.)* Origin: `specs/tracking/backlog.md` item 51
(§375.6 item 1) and §372.4, the first item.

Problem, measured at `0f90e3b6` with `tsc` 5.9.2 and `node`
24.22.1. `tsc` accepts each row.

| Program | This checker | `node` |
|---|---|---|
| `function f(n: i32) { if (n < 0) { n = 0; } return (): i32 => n; }` | S009 | 0 for -3 |
| `let x: i32 = 0; if (c) { x = 1; } const g = (): i32 => x;` | S009 | 1 |
| `let acc: i32 = 0; xs.forEach((x: i32): void => { acc += x; }); const g = (): i32 => acc;` | S009 | 6 |
| `for (let i: i32 = 0; i < 3; i++) { fs.push((): i32 => i); }` | S009 | 0 1 2 |
| A loop fills a `FixedArray`, then `const lookup = (i: i32): i32 => table[i];` | S009 | the table |
| `let a: A \| null = null; a = mk(); if (a === null) { return 0; } const g = (): i32 => a.x;` | S009, S011 | the field |
| `let x: i32 = 0; x = 1; const h = async (): Promise<i32> => x;` | S009 | 1 |

1. **The rule of §371 reads the whole function.** A binding with an
   assignment at any position is not captured by value. The value
   of a binding does not change after the last write that can run.
2. **A prototype with a position rule** accepted each row. In the
   interpreter, the development tier, and the ship tier, about 70
   programs gave the output of `node`: the rows of the table, each
   loop form, `switch`, `try` with `catch` and `finally`, a
   generator and an async function with a `yield` or an `await`
   between the write and the lambda, an async arrow, a counted
   binding, a value type with a path store (§375), and recursion.
3. **The position of a write is not sufficient.** The prototype
   showed four cases:
   - **A loop.** A write before the lambda in the same loop runs
     again after the lambda, if the declaration is outside the
     loop.
   - **A call.** In `((v: i32): void => { n = 5; })(keep(() =>
     n))` the write is before the lambda in the source and runs
     after it: a call reads its arguments first. The three tiers
     gave 0, and `node` gives 5.
   - **A path store** of a binding that has a whole assignment
     too. §375 rule 11 kept only the fact of the whole assignment,
     so `let u = new V(); u = new V(); const g = (): i32 => u.x;
     u.x = 9;` was a copy.
   - **A `let` with no initializer** that one path assigns. The
     definite assignment flow reads a lambda only for a capture by
     reference (§374 rule 9), so the capture copied no value.
4. **`tsc` keeps a narrowing fact in fewer programs.** With the
   position rule for the fact, the checker accepted six programs
   that `tsc` rejects (TS18047). Measured, `tsc` 5.9.2 keeps a fact
   of a binding with an assignment in a lambda only if:
   - no function in the scope of the binding assigns it (a
     callback and a lambda called at once included); and
   - the lambda starts after the end of the outermost statement
     that encloses the last assignment and does not enclose the
     declaration. A bare block is not such a statement.
5. **No corpus entry and no example changes** its `check` result
   with the prototype. 14 unit tests state the old rule.
6. **`check` of the largest corpus entry**, debug, mean of 20:
   12.0 ms at the pin, 12.1 ms with the prototype.

The prototype is reverted.

### 376.1 Rules

1. **A write of a binding** is an assignment of §371 rule 1 or a
   path store of §375 rule 1.
2. **The form.** The assignment fact of a binding holds each write
   as a site: its position, each loop that encloses the write and
   not the declaration, and each function that encloses the write
   and not the declaration. The position of a write is the end of
   the expression that does the store: the assignment expression
   with its right side, the update expression, the call of a method
   that stores through `this` with its arguments, or the read of a
   getter that stores. The store runs after each part of that
   expression: `n = keep((): i32 => n)` has its write after the
   lambda. A function site of a lambda that is
   the direct callee or a direct argument of a call has the span
   of that call. The parse stage records the sites.
3. **A binding declared in the head of a `for` is declared in that
   loop** for a lambda in the body of the loop. Each turn has a
   binding of its own in JavaScript, and a capture by value in the
   body gives the same value. For a lambda in the head, the `for` is
   a loop of each site.
4. **A write cannot run after a lambda that starts at `L`** if
   each of these holds:
   - the write is before `L`;
   - no loop of the site contains `L`;
   - `L` is not in a `case` test of a `switch` that holds the write
     and not the declaration (a `case` test after a `default` runs
     before the body of the `default`);
   - each function of the site is a staying lambda (§374 rule 1)
     that does not contain `L`, and `L` is not in the call of that
     lambda.
5. **A binding is stable at `L`** if no write of it can run after
   `L`. A binding with no write is stable at each point.
6. **A lambda that is not a staying lambda captures a binding that
   is stable at its start by value.** The rule holds for a sync
   lambda and an async arrow. If the capture crosses more than one
   lambda, `L` is the start of the outermost one.
7. **A staying lambda keeps the rule of §374**: it captures a
   binding with a write by reference. The lowering of a program
   that §375 accepts does not change.
8. **Each other capture is S009**, with the sites of §371, §374,
   and §375. The message names the line of the first write that
   can run after the lambda. If that write is before the lambda,
   the message states that the two are in one loop, or that the
   write is in a function that can run later.
9. **A lambda body starts with a fact of a binding** (§372 rule 1)
   if the binding has no write, or if each of these holds:
   - the binding is stable at the start of the lambda;
   - the two conditions of problem 4.
   The rule holds for a capture by value and by reference. If one
   of them does not hold, the body starts without the fact.
10. **Two predicates.** One states that a binding is stable at a
    point; the capture check calls it. One states that a lambda
    keeps the fact; the lambda entry calls it, and it calls the
    first. §372 rule 2 changes to this form.
11. **A capture by value is a read at the lambda** for the
    definite assignment flow. A binding with no value on a path to
    the lambda gives the diagnostic of a read before an assignment,
    with the class of a form that `tsc` accepts.
12. **The staying fact does not depend on the order of the check.**
    The capture check uses the parse record of a direct callee or
    argument. When the check of the program ends, each lambda that
    a capture decision read as a staying lambda must be one; if it
    is not, the capture is S009.
13. **A binding with a whole assignment and a path store has the
    sites of the two.** §375 rule 11 changes: the message is that
    of the write that rule 8 selects.
14. **A counted binding keeps the rules of §175.** §374 rule 10
    does not change.
15. **A program that the checker accepted before this section has
    the same output.**
16. **The three tiers agree.**

### 376.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected at each lambda: S009, or S011 in a staying lambda
   that reads a narrowed field.
2. **An accept entry**,
   `corpus/accept/a529-capture-after-the-last-write.ts`,
   `js-comparable: yes`: the rows of the table; a lambda in a loop
   with the write before the loop; a `let` of a loop body with a
   write before the lambda, in `for`, `while`, `do…while`, and
   `for…of`; the head binding of a `for` with a write in the body
   before the lambda; `switch`; `try`, `catch`, and `finally`; a
   generator with a `yield` and an async function with an `await`
   between the write and the lambda; `++` and a compound
   assignment; a lambda called at once that assigns, then a
   capture; a `let` with no initializer that each path assigns; a
   lambda in a `forEach` callback with the write before the call;
   a staying lambda after the last write that reads a narrowed
   field. No loop above 8 turns. The golden is checked by hand.
3. **Reject entries**, each with its measured `tsc` header:
   - `r582`: a write and a lambda in one loop, the declaration
     outside (S009; `tsc` accepts). The message has the text of
     rule 8.
   - `r583`: a `let` with no initializer, a write on one path,
     then a lambda (rule 11; `tsc` accepts).
   - `r584`: a write and a lambda in one `if` block, with a member
     read of a nullable binding in the lambda (S011; `tsc`
     TS18047).
   - `r585`: a lambda in the right side of an assignment of the
     binding that it reads, `sub = subscribe((): void => { … sub …
     });` (S009; `tsc` accepts).
4. **A test of the three tiers** for the forms that the corpus
   does not hold, in the test of §374 acceptance item 4 with no
   second C build: a value class with a field store and with a
   method store before the lambda; a value class binding of a loop
   body; a counted binding; a class instance with a collection
   between the capture and the call; recursion.
5. Unit tests, each with a control of the same shape that gives
   the other result:
   - rule 2: a lambda in the right side of an assignment and of a
     compound assignment of the binding, in an argument of a method
     that stores through `this`, and in the right side of a path
     store (each S009), with the same lambda after the statement
     (accepted);
   - rule 3: the head binding with a write in the body before and
     after the lambda, and a lambda in the update with a write in
     the condition (S009);
   - rule 4, the `case` test: a write in a `default` body and a
     lambda in a later `case` test (S009), with the lambda after
     the `switch` (accepted);
   - rule 4: each condition alone; nested loops with the
     declaration at each level; a `while` condition that holds the
     lambda; the two programs of problem 3 with a call; a write in
     a `const` lambda; a write in a default value of a parameter;
   - rule 6: each lambda form; two levels of lambdas;
   - rule 7: a staying lambda after the last write is a capture
     by reference in the HIR;
   - rule 8: the three message forms;
   - rule 9: each program of the narrowing measurement against
     `tsc` 5.9.2, with the six programs that `tsc` rejects, and a
     bare block (accepted);
   - rule 10: the test of §372 rule 2 has the two predicates: a
     kept fact implies a stable binding, for each row;
   - rule 11: one path, each path, a write after the lambda;
   - rule 12: an argument of a user method with the name
     `forEach` that assigns, then a capture (S009);
   - rule 13: the program of problem 3;
   - rule 14: a counted binding with a write before the lambda.
6. Each test that states the old rule has the new rule. The report
   lists each one with its old and its new result.
7. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it (design invariant 5).
8. **The rejection tables are total** (§154): each changed message
   moves its witness texts, and each example of a site shows a
   form that stays rejected.
9. The texts that state the capture rule are correct: the language
   reference, the tutorials, and the examples. The report lists
   each row of `collisions.md` that states the old rule, for the
   contract owner.
10. A test of rule 15: each accept entry keeps its golden, and the
    LIR text snapshot moves only for the new entry.
11. Cost: the report states the time of `check` on the largest
    corpus entry at the pin and after, and on a program with one
    binding and 2,000 writes.
12. `tools/gate.sh full` passes.

### 376.3 Sections this one amends

- §371 rule 7 and §374 rule 4: a binding that is stable at the
  lambda is not in the rule.
- §372 rule 2 and §372.4, the first item: rules 9 and 10.
- §374 rule 8: a fact of a binding captured by reference follows
  rule 9.
- §374 rule 9: rule 11.
- §375 rule 11 and §375.4, the second item: rules 13 and 6.
- Collisions C5, C7, and C24 row 36.

### 376.4 Not in this section

- A lambda in a staying lambda that assigns the binding before it
  (`xs.forEach((x: i32): void => { acc += x; fs.push((): i32 =>
  acc); })`). The outermost lambda sets `L`.
- A lambda in an argument of the call that holds the write.
- A write that can run after the lambda (a shared cell,
  `backlog.md` item 16).
- A local function that reads a binding with an assignment (S100).

### 376.5 Phase Review

Form.

- The assignment fact of a binding with a write is a list of write
  sites (`BindingAssignment::Written`,
  `compiler/src/parse/assignment.rs`). A site has the start of the
  write for a message, the end of the storing expression for the
  rule, its loops, its functions with the call span of a direct
  callee or argument, the `case` tests of its `switch` statements,
  and the statement end that `tsc` reads. The head of a `for` that
  declares the binding is a loop of each site.
- An index of the list holds each distinct region with its first
  site. A query at a point is a binary search and a walk up the
  regions that hold the point; it reads no site.
- Two predicates (`compiler/src/check/write_position.rs`):
  `stability` gives the first write that can run after a point, and
  `Local::keeps_fact_at` adds the two conditions of `tsc`.
- A capture decision records each lambda that it read as a staying
  lambda. One check when the check of the program ends reports a
  recorded lambda that is not one (`compiler/src/check/staying.rs`).
- The path stores of §375 are sites of the same list.

Measured.

| Item | Result |
|---|---|
| `a529` at the contract pin | 24 diagnostics: 21 S009; S011 and S100 in the staying lambda that reads a narrowed field |
| `a529` after | Equal output in the three tiers and in `node` 24.22.1; 19 lines, correct by hand; `tsc` accepts |
| `r582` to `r585`: `tsc` 5.9.2 | accepts, accepts, TS18047, accepts |
| The seven rows of the problem table | Accepted; the output is that of `node` |
| The emitted C of the 403 accept entries that emit C | Equal to the pin for each |
| `check` of each file of `corpus/accept`, `corpus/reject`, and `examples`, against the pin | Differences: `a529`, `r583`, `r584` only |
| Narrowing against `tsc`: 21 programs of the measurement, 48 of the first review, 28 of the second | Equal for each |
| The three-tier test | One program, one C build, 1.33 s before and 1.63 s after; equal to `node` |
| The 15 tests that stated the old rule | Each has the new rule and a row that stays rejected |
| The LIR text snapshot | Moved: the block of `a529` is new; each other block is equal |
| `check` of the largest corpus entry, debug, mean of 20 | 12.0 ms at the pin, 12.0 ms after (median) |
| `check` of one binding with 2,000 writes and 2,000 captures | 404 ms; the same program with a `const` copy is 405 ms after and 401 ms at the pin |
| `check` of 1,000 staying callbacks that write and 1,000 captures | 1.46 s with the first form; 0.36 s after; the control is 0.33 s |
| `compiler/tests/capture_after_the_last_write.rs` | 16 tests, 94 checker calls, 0.09 s |

Phase Review, two rounds (each a subagent with no context).

- First: no CRITICAL, 1 MAJOR, 4 MINOR.
  - MAJOR, fixed. The position of a write was the start of its
    target. `sub = subscribe((): void => { … sub … });` was
    accepted: the tiers gave the copy, and `node` gives the stored
    value. The same held for a compound assignment, `??=`, a path
    store, and an argument of a method that stores through `this`.
    Rule 2 states the end of the storing expression.
  - MINOR, fixed: a lambda in the update of a `for` with a write of
    the head binding in the condition (rule 3); the cost of writes
    in staying callbacks; one rule line of a diagnostic.
  - MINOR, open: §376.6 item 1.
- Second: no CRITICAL, no MAJOR, 2 MINOR.
  - MINOR, fixed. A write in a `default` body and a lambda in a
    later `case` test: the test runs first. Rule 4 has the
    condition.
  - MINOR, open: §376.6 item 2. Older than this section.
  - The review found no other program with a write after the
    lambda in about 85 forms, and no form that this checker
    accepts and `tsc` rejects.
- The change after the second review is one condition with its
  test. It has no third review.

`tools/gate.sh full` on the tree before this record:

```text
gate full 3d07219744a45022370b68bfb3b5f23b45a33d41 dirty:40 debug 4446/0/10 release 4423/0/10 skips 2/0 clippy 4/10/13 goldens-moved 1 exit 0
```

`tools/hygiene.sh`: exit 0.

### 376.6 Open

1. Forms that `tsc` accepts and this checker rejects:
   - *(realistic)* a read after a staying lambda that reads a
     binding and does not write it: the fact ends at the lambda
     (§374 rule 8). `a = mk(); if (a !== null) { xs.forEach((x:
     i32): void => { print(`${a.x}`); }); print(`${a.x}`); }`.
   - a `let` with no initializer that a lambda called at once
     assigns, then a capture (§374.4);
   - a lambda in the init of a `for` (rule 3).
2. *(contrived)* A default value of a parameter that assigns
   another parameter has no effect: `function d(n: i32, m: i32 = (n
   = 7)): i32 { return n; }` gives 1 in each tier, and `node` gives
   7. Older than this section.
3. Rule 4 for a `case` test rejects more than the minimum: a write
   in the discriminant or in an earlier clause counts too.
4. A capture reports the first lambda of rule 12 that is not a
   staying lambda, not each one.
5. The staying span record of the checker only grows. A check that
   a rollback removes can leave a span. No program that reaches
   this was found.
6. The items of §376.4.
