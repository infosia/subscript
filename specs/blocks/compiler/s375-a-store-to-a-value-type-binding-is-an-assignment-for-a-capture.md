<!-- §375 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 375. A store to a value type binding is an assignment for a capture

*(Added 2026-12-01.)* Origin: `specs/tracking/backlog.md` item 49
(§374.6 item 1), and the owner decision of 2026-12-01: a capture of
a value type binding does not show that it is a copy.

Problem, measured at `24584156` with `node` 24.22.1 and a shim for the
decorator (`@ValueType class V { x: i32 = 0; bump(): void { this.x
+= 10; } }`, `class Box { n: i32; }`). The three tiers agree at each
row.

| Program | `node` | Each tier |
|---|---|---|
| `const w = new V(); [1, 2, 3].forEach((x: i32): void => { w.x += x; }); w.x` | 6 | 0 |
| The same with `let w` | 6 | 0 |
| `const a: FixedArray<i32, 2> = [0, 0]; [1, 2, 3].forEach((x: i32): void => { a[0] += x; }); a[0]` | 6 | 0 |
| `const w = new V(); const g = (): i32 => w.x; w.x = 5; g()` | 5 | 0 |
| `const w = new V(); [1, 2].forEach((x: i32): void => { w.bump(); }); w.x` | 20 | 0 |
| `const w = new V(); ((): void => { w.x = 7; })(); w.x` | 7 | 0 |
| `const a: FixedArray<Box, 2> = [new Box(1), new Box(2)]; const g = (): i32 => a[0].n; a[0] = new Box(7); g()` | 7 | 1 |
| `const a: FixedArray<Box, 2> = …; const g = (): void => { a[0].n += 10; }; g(); a[0].n` | 11 | 11 |
| `for (const x of xs) { w.x += x; }` | 6 | 6 |

1. **A value type is inline in its binding**: a `@ValueType` class
   and a `FixedArray` (C2). A lambda captures a binding with no
   assignment by value (§371 rule 3), so the capture is a copy.
2. **The copy shows when a store goes into the storage of the
   binding**: a field store, an element store, or a call of a method
   that stores through `this`. A store before the lambda, after it,
   or in it has this effect.
3. **The source does not show the copy.** An assignment, a pass, and
   an index show a copy by their form (C2). A capture has no form.
   `tsc` and `node` see one object.
4. **C5 has the rule for a scalar**: a lambda captures by value only
   a binding that does not change. A value type binding with a store
   to its storage changes.
5. **One rejection has the same reason**: `this` of a `@ValueType`
   method in a lambda (C24 row 15, "the capture is a copy").
6. **A prototype** made a store to the storage an assignment of the
   binding for the capture rule. In the three tiers, 20 programs
   with a staying lambda (§374 rule 1) gave the value of `node`,
   with no change of the LIR lowering. The programs include each row
   of the table with a staying lambda, a nested path, a `FixedArray`
   of a value class and of a `FixedArray`, nested staying lambdas, a
   parameter, the variable of a `for…of`, a generator and an async
   function as the function, a `sort` comparator, `Map.forEach`,
   recursion, and a collection in the callback.
7. **One existing program changes.** A sweep of the corpus, the
   examples, and the test programs found `a406` only: three captures
   of a `FixedArray` with an element store in the function.
8. **No built-in method of a `FixedArray` stores to its receiver.**
   `fill`, `sort`, `reverse`, `copyWithin`, `splice`, and `shift`
   are S014, and `push` and `pop` are S018.

The prototype is reverted.

### 375.1 Rules

1. **A path store is a store to a place inside the storage of a
   binding.** The root of the place is the binding. Each step is a
   field of a value class or an element of a `FixedArray`, and the
   object of each step has a value type. The forms: an assignment, a
   compound assignment, `++`, and `--`.
2. **A step through a reference ends the path.** `a[0].n += 10` for
   a `FixedArray<Box, 2>` is not a path store of `a`: the object of
   the last step is a reference. `a[0] = new Box(7)` is one.
3. **A call of a method that stores through `this` is a path store
   of its receiver**, where the receiver is a place of rule 1 or the
   binding. The same holds for a read of a getter that stores
   through `this`. A value class has no write accessor (S100).
4. **A method of a value class stores through `this`** if its body
   has a path store with the root `this`, or a call of rule 3 with a
   receiver that has the root `this`. The checker derives the fact
   from the parse record and the class shapes, not from a checked
   body, so the fact does not depend on the order of the bodies.
   The derivation is total for recursion between methods. Its cost
   is linear in the members and the bindings of the program.
5. **A binding of a value type with a path store has an assignment
   for the capture rule** (§371 rules 3 and 7). The rule holds for a
   `const`, a `let`, a parameter, the variable of a `for…of`, and a
   name of a binding pattern. The path store can be in the function,
   in a lambda, or in the two, at each position of the source.
6. **A staying lambda captures such a binding by reference** (§374
   rules 3 and 4). A read and a store in the lambda use the storage
   of the binding.
7. **Each other lambda that captures such a binding is S009**, with
   a site of its own. `tsc` accepts the form. The message names the
   binding, states that it has a value type with a store at a line,
   and states that the capture is a copy. It gives the three forms
   that are accepted: the lambda as a direct callback of a built-in
   such as `forEach`, a copy in a `const` before the lambda if the
   lambda only reads the binding, and a reference class.
8. **A binding of a value type with no path store and no assignment
   is captured by value**, as today. The copy has no effect that a
   program can read.
9. **The form**: the assignment fact of a binding (§371 rule 1)
   states the path store, with the position of the first and of the
   last. The parse stage records each candidate with its steps; the
   checker reads the types of the steps (rules 1 to 3). The one
   predicate of §372 rule 2 reads the fact.
10. **The variable of a `for…of` with a path store is captured by
    reference** by a staying lambda. §374 rule 10 holds for an
    assignment of the variable itself.
11. **A whole assignment keeps its rule.** A binding with a whole
    assignment and a path store has the fact and the message of the
    whole assignment (§374).
12. **Each copy that has a form stays a copy** (C2): an assignment,
    a pass, an index, and the variable of a `for…of`. `const c = w;`
    before a lambda is a copy, and the lambda captures `c`.
13. **`this` of a `@ValueType` method in a lambda stays rejected**
    (C24 row 15). *(Amended by §385, 2026-12-03: a staying lambda
    in a method or a getter has the receiver.)*
14. **No lowering changes.** The capture record and the address
    form of §374 rule 7 carry the capture.
15. **The three tiers agree.**

### 375.2 Acceptance

1. **Red first.** At the contract pin the accept entries of item 2
   print the value of the column "Each tier" at each row.
2. **Two accept entries.** Each golden is checked by hand against
   the `node` values of the measurement.
   - `corpus/accept/a527-store-to-a-fixed-array-binding-from-a-staying-lambda.ts`,
     `js-comparable: yes`: only `FixedArray` bindings and reference
     classes. An element sum in `forEach`; a `let` and a `const`; a
     `FixedArray` of a `FixedArray`; a slot store of a
     `FixedArray<Box, 2>` in a callback and a read after it; a store
     in the function between two callbacks that read; a lambda that
     the program calls at once; nested staying lambdas; `reduce`,
     `map`, and `Map.forEach` as the built-in.
   - `corpus/accept/a528-store-to-a-value-class-binding-from-a-staying-lambda.ts`,
     `js-comparable: no C2`: a field sum; a nested value class; a
     `FixedArray` of a value class; a method that stores through
     `this` in a callback, direct and through a second method; a
     parameter, with the value of the caller after the call (a
     copy, C2); the variable of a `for…of` over an array of a value
     class, with the element after the loop (a copy, C2); a
     `const c = w;` copy that a `const` lambda captures, with a
     store to `w` after it; a lambda that calls a method with no
     store, in a `const`.
3. **Reject entries**, each S009 with the site of rule 7 and a
   header that states what `tsc` does, measured:
   - `r579`: a `const` lambda that reads a field, a field store
     after it, then the call (row 4 of the table).
   - `r580`: a `const` lambda that calls a method that stores
     through `this`.
   - `r581`: row 7 of the table (a slot store of a `FixedArray` of a
     reference class).
4. **`a406` changes.** `capturedCopy` takes each copy in a `const`
   (rule 12): one before the element store, for the first lambda,
   and one after it, for the second. The golden does not change.
   The header does not name C5.
5. Unit tests, each with a control of the same shape that gives the
   other result:
   - rule 1: each store form, for a field, an element, and a nested
     path of two and of three steps;
   - rule 2: the two programs, in a `const` lambda (accepted, S009);
   - rules 3 and 4: a method that stores, a method that reads, a
     method that calls a method that stores, two methods that call
     each other, a method of a nested field, a getter that stores;
   - rule 5: each binding kind, and each position of the store
     (before the lambda, after it, in it, in a second lambda);
   - rule 7: a `const` lambda, a lambda that the function returns,
     an argument of a user function, an async arrow; the message
     has the line of the store;
   - rule 8: a capture with no store in each lambda form;
   - rule 9: the predicate test of §372 has rows for a value type
     binding with and without a path store;
   - rule 11: the message of a binding with the two;
   - rule 13: the existing rejection, in a staying lambda;
   - problem 8: a test that fails if a `FixedArray` method that
     stores to its receiver is accepted.
6. **A test of the three tiers** for the forms that the corpus does
   not hold: a generator and an async function as the function, a
   `sort` comparator, recursion, a collection in the callback while
   the binding holds a `FixedArray` of a reference class. It is in
   the test of §374 acceptance item 4, with no second C build. The
   row of that test for a value type field store has the value of
   this section.
7. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it (design invariant 5).
8. **The rejection tables are total** (§154) for the new site, with
   an alternative that the checker accepts.
9. The texts that state the capture rule are correct: the language
   reference, the tutorials, and the examples. The report lists
   each row of `collisions.md` and of `warnings.md` that states the
   old rule, for the contract owner.
10. The LIR text snapshot moves only for a new entry. Each other
    accept entry keeps its golden.
11. Cost: two accept entries with no loop above 8 turns. The report
    states the time of `check` on the largest corpus entry at the
    pin and after.
12. `tools/gate.sh full` passes.

### 375.3 Sections this one amends

- §371 rule 3: a path store is an assignment for a binding of a
  value type.
- §374 rule 10: rule 10 of this section.
- §374.4, the item of a field store, and §374.6 item 1 close.
- Collisions C2 and C5, and the recorded miss of W004 for a write
  to a captured copy.

### 375.4 Not in this section

- `this` of a `@ValueType` method in a staying lambda (rule 13). The
  address form can carry it.
- A lambda created after the last path store. It is S009; the value
  does not change after that point, and a copy in a `const` is the
  form.
- A lambda that is not a staying lambda and stores to a value type
  binding (a shared cell, `backlog.md` item 16).
- W004 for a store through a capture by reference to a copy binding
  that nothing reads.

### 375.5 Phase Review

Form.

- The assignment fact of a binding has a kind for a path store
  (`BindingAssignment::PathStored`), with the first and the last
  position. `Local::captured_by_value` reads it.
- The parse stage records each member path with the root of a
  binding or of `this`, with its steps and its end: a store, a
  call, or a read (`compiler/src/parse/assignment.rs`). Parentheses,
  `!`, and `satisfies` are not steps.
- The checker reads the types of the steps and derives the fact of
  each member of a value class (`compiler/src/check/path_store.rs`).
  The facts are in one record of the checker. The record is valid
  for one state of the class table: each change of the table gives
  the table a new number, and the record with an old number is
  empty.
- One predicate states that a type is inline in a binding
  (`is_inline_value_type`).

Site this section adds: `ValueTypePathStoreCapture` (rule 7).

Measured.

| Item | Result |
|---|---|
| `a527` at the contract pin | 9 of 10 lines differ from the golden |
| `a528` at the contract pin | 9 of 11 lines differ from the golden |
| `r579` to `r581` at the contract pin | Accepted |
| `a527` after | Equal output in the three tiers and in `node` 24.22.1; the golden is correct by hand |
| `a528` after | Equal output in the three tiers; correct by hand; `node` with a shim differs at 3 lines, each a copy with a form (a pass, the variable of a `for…of`, `const c = src`) |
| `r579` to `r581`: `tsc` 5.9.2 | Accepts each |
| The 9 rows of the problem table | S009 at rows 4 and 7; each other row is accepted; `tsc` accepts each row |
| `a406` | The source has the two `const` copies; the golden did not move |
| The three-tier test | One program, one C build, 0.92 s before and 1.33 s after; 24 lines equal to `node` |
| The LIR text snapshot | Moved: the block of `a406` only. No new entry is async or a generator |
| `check` of the largest corpus entry, debug, mean of 20 | 12.2 ms at the pin, 12.1 ms after |
| `check` of a program of 3,302 lines with 10 value classes and 6,000 method calls on bindings, debug | 1,374 ms at the pin; 5,392 ms with the first form of the method fact; 1,443 ms after |
| A count of the path checks for a chain of K methods and N bindings | At most `4 * (K + N)`; with no shared record, 10,100 for K = N = 50 |
| `compiler/tests/value_type_path_store_capture.rs` | 11 tests, 130 checker calls |

Phase Review (a subagent with no context): no CRITICAL, 1 MAJOR,
7 MINOR.

- MAJOR, fixed. The checker derived the method facts again for each
  binding, and the time of `check` was quadratic. The facts are in
  one record, and a query reads only the members that the binding
  reaches.
- MINOR, fixed: `satisfies` hid a path store; the message gave the
  `const` copy for a lambda that stores (rule 7 has the condition
  now); two cost lines of the test file; the test of problem 8 did
  not read the full set of `FixedArray` methods; a comment of an
  example.
- MINOR, open: §375.6 items 1 and 2.
- The review found no form that this checker accepts and `tsc`
  rejects, and no program where a tier differs from another.
- The changes after the review have no second review. The cost is
  measured again, and each other change has a test that fails
  without it.

`tools/gate.sh full` on the tree before this record. The first run
stopped at the build: a new test had a warning for a result with no
use. The run after that correction:

```text
gate full 5de7b1e21ce60cb10cca3d5406cfcec20446bbb8 dirty:41 debug 4428/0/10 release 4405/0/10 skips 2/0 clippy 4/10/13 goldens-moved 1 exit 0
```

`tools/hygiene.sh`: exit 0.

### 375.6 Open

1. *(realistic)* A lambda created after the last path store is
   S009 (§375.4): a program fills a `FixedArray` in a loop and then
   makes a lambda that reads it. The copy in a `const` is the form.
2. A capture with two reads gives two diagnostics. Each S009 site
   of a capture does the same.
3. The items of §375.4.
