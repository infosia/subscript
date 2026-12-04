<!-- §378 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 378. The null fact holds for a field path and a global

*(Added 2026-12-02.)* Origin: `specs/tracking/backlog.md` item 50
(§374.6 items 2 and 4, §377.5 item 1).

Problem, measured at `06b64f53` with `tsc` 5.9.2 (`class A { x: i32
= 1; }`, `mk()` returns `A | null`, `class H { a: A | null = null;
}`).

| Program | This checker | `tsc` |
|---|---|---|
| In a method: `this.a = null; this.fill(); if (this.a !== null) { return this.a.x; }` | accepts | TS2339 |
| `h.a = null; fill(h); if (h.a !== null) { h.a.x }` | accepts | TS2339 |
| `h.a = null; if (h.a === null) { return; } h.a.x` | accepts | TS2339 |
| A module `let g`: `g = null; fill(); if (g !== null) { g.x }` | accepts | TS2339 |
| `this.a = null; const r = this.a; return r === null ? 0 : r.x;` | accepts | TS2339 |
| `let a: A \| null = null; ((): void => { print(`${a === null}`); })(); if (a !== null) { a.x } a = mk();` | accepts | TS2339 |
| `this.a = null; this.a = mk(); if (this.a !== null) { this.a.x }` | accepts | accepts |
| `fill(); if (g !== null) { g.x }` | accepts | accepts |
| `this.best = null; for (const x of xs) { if (…) { this.best = x; } } if (this.best !== null) { this.best.x }` | accepts | accepts |

1. **Each of the first six rows breaks design invariant 5.** The
   form "store null, call a function that fills, test" is a usual
   form. `tsc` reads the reference as `null` after the store of the
   `null` literal, and a call does not end that.
2. **§374 rules 16 and 17 have the fact for a local only.**
3. **`tsc` 5.9.2, measured on 77 programs:**
   - A store of the `null` literal gives the fact to each reference
     that `tsc` narrows: a field path with the root `this`, a
     local, a parameter, or a global, at each depth; a module
     `let`; a static field.
   - A store of a reference that has the fact gives the fact, and a
     declaration with such an initializer gives it to the new local.
   - A declaration that the function does not hold gives no fact: a
     field initializer, and the declaration of a module global.
   - `null as T | null`, a conditional value, and a store on one
     path of an `if` give no fact.
   - The fact holds at a join if it holds on each path.
   - A store to the reference or to a prefix of it ends the fact,
     with each value. A loop with such a store has no fact at its
     head.
   - A call, an `await`, a `yield`, a store through an alias, and a
     store in a callback do not end the fact.
   - A lambda that the program calls at once is in the flow: its
     body starts with the fact, and a store in it ends the fact.
     Each other function body starts with no fact.
4. **A prototype** with these rules agreed with `tsc` on the 35
   programs that the checker accepts today and `tsc` rejects, with
   one exception (§378.4, the first item). No accept entry and no
   example changed its `check` result. `check` of the largest
   corpus entry was 11.9 ms before and with the prototype.

The prototype is reverted.

### 378.1 Rules

1. **The null fact is a fact of a place**: a local (§374 rule 16),
   a field path that the narrowing flow has a key for, a module
   global, and a static field.
2. **A store of the `null` literal to a place gives the fact.** A
   store of a place that has the fact gives the fact, and a
   declaration with such an initializer gives it to the local. *(Amended by §403.)* A null test gives the fact too.
3. **The fact follows the narrowing flow of §162**: it holds at a
   point if it holds on each path to the point.
4. **A store to the place or to a prefix of its path ends the
   fact**, with each value, in the flow of the function. The loop
   summary reads such a store in the loop body.
5. **A call does not end the fact.** An `await`, a `yield`, and a
   lambda that is not called at once do not end it. C17 does not
   apply to the null fact.
6. **A lambda that the program calls at once**: its body starts
   with each null fact. After it, a fact of a local ends only if
   the lambda holds a write of the local (§377 rule 7), and a fact
   of a path ends if the body stores to the path or to a prefix.
7. **Each other function body starts with no null fact.**
8. **A read of a place that has the null fact and a non-null fact
   together is rejected** (§374 rule 17), for each place of rule 1
   and at each read position: a member read, a read of a global, a
   read of a static field, and a callee. A store target is not a
   read. *(Amended by §395.)* A read that meets a declared type is
   accepted.
9. **The message** names the place, states that TypeScript reads it
   as `null` after the store at a line, that a call or a callback
   does not change that, and that `null as T | null` in the store
   is the form. The class follows §374 rule 17: a form that `tsc`
   rejects for a member use, and a form that `tsc` accepts for the
   others.
10. **`null as T | null` is accepted in a store to each place** and
    gives no fact (§374 rule 18).
11. **The residual policy.** The rule follows `tsc` for the places
    of rule 1. Where the two differ, the checker rejects. A form
    that the checker accepts and `tsc` rejects is in §378.4 with
    its reason.
12. **No lowering changes.**

### 378.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 3
   is accepted.
2. **An accept entry**,
   `corpus/accept/a531-null-store-then-a-fill-with-the-as-form.ts`,
   `js-comparable: yes`: `this.a = null as A | null;` then a method
   that fills, a test, and a member read; the same for a field of a
   local and for a module global; a store of null and then a store
   of a value before the test; a search loop that starts with a
   store of null to a field and to a global; a field initializer
   and a test in a method with no store; a `forEach` callback that
   tests and reads a field after a store of null outside it. The
   golden is checked by hand. `tsc` accepts the entry.
3. **Reject entries**, each with its measured `tsc` header
   (TS2339):
   - `r586`: the first row of the table.
   - `r587`: the fourth row (a module global).
   - `r588`: the fifth row (a copy).
   - `r589`: the sixth row (a lambda called at once that reads).
4. Unit tests, each with a control of the same shape that gives the
   other result, with the `tsc` 5.9.2 result of each row as data:
   - rule 1: each place kind, and a path of two levels;
   - rule 2: the literal, a copy from a local and from a field, a
     declaration; `null as`, a conditional value, and `??=` of a
     non-null value (no fact);
   - rule 3: the two arms of an `if`, one arm, a loop body;
   - rule 4: a store of a value, of a nullable value, to a prefix,
     and in a loop body after the test;
   - rule 5: a function call, a method call, `await`, `yield`, a
     store through an alias, a store in a `forEach` callback;
   - rule 6: the four cases (a body that reads, a body that stores a
     value, a local with and without a write);
   - rule 7: a callback, a method, and a function that test and
     read the place;
   - rule 8: each read position, a store target (accepted), and the
     uses that `tsc` accepts (rejected here, with the class of a
     form that `tsc` accepts);
   - rule 9: the two classes;
   - rule 10: each place kind.
5. The row of the §374 test for a copy with a type annotation and
   a second test has the class of a form that `tsc` rejects.
6. The tests that compare the checker with `tsc` record the forms.
   The round runs `tsc` 5.9.2 on each program of the new test file.
   If a form of this section is accepted and `tsc` rejects it, and
   it is not in §378.4, the round stops and reports it.
7. **The rejection tables are total** (§154) for each changed or
   new message.
8. Each accept entry of the corpus and each example keeps its
   result and its golden. The LIR text snapshot does not move.
9. The texts that state the rule are correct: the language
   reference and the tutorials.
10. Cost: the report states the time of `check` on the largest
    corpus entry at the pin and after.
11. `tools/gate.sh full` passes.

### 378.3 Sections this one amends

- §374 rules 16 and 17: the places of rule 1, and rule 6.
- §374.6 item 2 and §377.5 item 1 close. §374.6 item 4 closes for
  a copy with a type annotation.
- Collision C7.

### 378.4 Not in this section

- A store of `null` in a lambda that the program calls at once
  gives no fact after the call: `((): void => { h.a = null; })();
  if (h.a !== null) { h.a.x }` is accepted, and `tsc` gives TS2339.
  The flow does not read the exit of the body.
- *(Closed by §394, 2026-12-03.)* `h.a ??= null;` gives the fact, and `tsc` gives none. The same
  holds for a local today.
- An element of an array (`xs[0] = null`). The read is S011 today.
- A read that `tsc` accepts and rule 8 rejects: `this.a = null;
  this.fill(); if (this.a !== null) { return this.a; }`. The
  message gives the form.
- The statements at the top level of a module. The flow of the
  null fact reads function bodies: `g = null; fill(); if (g !==
  null) { g.x }` at the top level is accepted, and `tsc` gives
  TS2339.
- *(Closed by §398, 2026-12-04.)* A copy with no type annotation and a later store: `let r =
  this.a; r = mk();` after a store of null. `tsc` gives `r` the
  type `null` (TS2322).
- A local that a callback in a lambda called at once writes: the
  fact ends (rule 6), and `tsc` keeps it.
- A copy in the branch and a member read of the copy: `if (a !==
  null) { const r = a; return r.x; }`. The copy is rejected with
  the class of a form that `tsc` accepts; `tsc` rejects `r.x`.

### 378.5 Phase Review

Form.

- The null fact is a fact of a place (`FactKind::Null`, with the
  line of the store; `NullPlace` in
  `compiler/src/check/narrowing_fact.rs`). A local ends at a write
  of the local; each other place ends at a store to its path or to
  a prefix.
- The narrowing flow makes the fact at a store and at a
  declaration, and reads the fact of the source before the store
  ends the fact of the target (`compiler/src/check/narrowing.rs`).
- One function holds rule 8 and the message
  (`reject_null_fact_read`, `compiler/src/check/staying.rs`). The
  read of a local, of a global, of a field, of a static field, and
  each callee call it. A store target does not go through a read
  position.
- The mark that selects the class of the diagnostic has the span of
  its operand as its key.
- The flow finds the null facts that a statement ends by key, and
  writes the fact set only if a fact changes. The join of an `if`
  walks the two sets one time.

Measured.

| Item | Result |
|---|---|
| `r586` to `r589` at the contract pin | Accepted |
| `r586` to `r589` after | S011 with the message of rule 9; `tsc` 5.9.2 gives TS2339 for each |
| `a531` | 10 lines, correct by hand; accepted at the pin and after; `tsc` accepts |
| `tsc` 5.9.2 on the 104 rows of the test file | Equal to the recorded column for each |
| Rows that the checker accepts and `tsc` rejects | The four forms of §378.4 only |
| The review: about 110 usual programs that `tsc` accepts (a reset of a state, a cache, a list, a tree, a pool, a search loop, `try`, `switch`) | Each program that the pin accepts is accepted, with the exception of the reads of §378.4, the fourth item |
| The review: 28 programs with a local, against the pin | 5 changed, each by rule 2 or rule 6, and `tsc` rejects each |
| The form of the message in 7 rejected programs | With `null as A \| null` in the store, the checker and `tsc` accept each |
| `check` of each file of the corpus and the examples, against the pin | Differences: `r586` to `r589`; `r578` has the new message |
| The LIR text snapshot and each golden | Not moved |
| `check` of the largest corpus entry, debug, mean of 20 | 12.1 ms at the pin, 12.1 ms after |
| `check` of one method with N stores of null and N tests, debug | N = 250: 0.07 s at the pin, 0.63 s with the first form, 0.12 s after. N = 1,000: 0.37 s, 8.99 s, 1.03 s |
| `check` of one method with 1,000 stores of a value and 1,000 tests | 12.07 s at the pin, 9.85 s after |
| `compiler/tests/null_fact_of_a_place.rs` | 12 tests, 107 checker calls, 0.08 s |

Phase Review (a subagent with no context): no CRITICAL, 1 MAJOR, 5
MINOR. The review ran about 235 programs through the checker, the
pin, and `tsc`.

- MAJOR, by the text of the contract: acceptance item 5 stated that
  §374.6 item 4 closes, and the plain copy keeps the class of a
  form that `tsc` accepts. The program is rejected with each class.
  The contract has the correct statement now; the form is in
  §378.4.
- MINOR, fixed: `this.a = this.a;` after a store of null lost the
  fact; two tests compared two columns of a table and did not call
  the checker; 12 rows had no control.
- MINOR, fixed in part: the cost of many null facts in one method.
  The row of the table for N = 1,000 is 2.8 times the pin.
- MINOR, open: §378.6.
- The changes after the review have no second review. The corpus
  comparison and the test file with its `tsc` column are measured
  again.

`tools/gate.sh full` on the tree before this record:

```text
gate full fe1694616a293d93fa009282780669b2ebed8142 dirty:27 debug 4465/0/10 release 4442/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 378.6 Open

1. The items of §378.4. The second and the fifth are realistic.
2. Each `if` copies the fact set one time for its narrowed branch.
   A method with 1,000 live facts and 1,000 tests has a cost that
   is quadratic, as at the pin. A fact set that the branches share
   removes it.
3. The message gives `null as T | null` for a declaration with a
   type annotation too (`let a: A | null = null as A | null;`).
4. After a lambda that the program calls at once, a store in the
   body to a path with the root of a lambda parameter ends the fact
   of an outer place of the same name.
