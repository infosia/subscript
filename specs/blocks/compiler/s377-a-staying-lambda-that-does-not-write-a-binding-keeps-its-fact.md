<!-- §377 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 377. A staying lambda that does not write a binding keeps its fact

*(Added 2026-12-02.)* Origin: `specs/tracking/backlog.md` item 52
(§376.6 item 1).

Problem, measured at `d5d7a617` with `tsc` 5.9.2 (`class A { x: i32
= 1; }`, `mk()` returns `A | null`). Each program has `let a: A |
null = mk();`, a test that makes `a` non-null, and a write of `a`
at another place, so a staying lambda captures `a` by reference
(§374 rule 3).

| After the test | This checker | `tsc` |
|---|---|---|
| `xs.forEach((x: i32): void => { print(`${a.x}`); }); a.x`, the write before the test | S011 at the second read | accepts |
| `xs.forEach((x: i32): void => { n += a === null ? 0 : 1; }); a.x; a = mk();` | S011 | accepts |
| `for (const x of xs) { ys.forEach((y: i32): void => { print(`${a === null}`); }); a.x }` then `a = mk();` | S011 | accepts |
| `const r: i32 = ((): i32 => a === null ? 0 : 1)(); a.x; a = mk();` | S011 | accepts |
| `xs.forEach((x: i32): void => { print(`${x}`); }); a.x` | accepts | accepts |
| `xs.forEach((x: i32): void => { a = null; }); a.x` | S011 | accepts |

1. **The cause is §374 rule 8**: a fact of a binding that a lambda
   captures by reference ends at the lambda. The rule does not read
   if the lambda writes the binding.
2. **A staying lambda with no write of the binding cannot change
   it.** The lambda runs only during its call, and each write of a
   binding is a site of its assignment fact (§376 rule 2), with the
   functions that hold it.
3. **The last row stays rejected.** `node` stops at the read, and
   `tsc` does not see the store (§374 problem 5).

### 377.1 Rules

1. **A fact of a binding ends at a staying lambda only if a write
   site of the binding is in the lambda.** A write in a lambda that
   the lambda holds is in it.
2. **The loop summary** (§162 rule 3, §374 rule 8) reads a staying
   lambda as a store to a binding only for such a binding.
3. **The fact at the start of the lambda body does not change**
   (§376 rule 9).
4. **The null fact does not change** (§374 rules 16 and 17).
5. **A fact of a field path does not change** (C17).
6. **No lowering changes.**
7. **The form.** The capture record of the HIR states that the
   lambda holds a write site of the binding. The checker sets the
   fact from the write sites of the binding (§376 rule 2). Each
   consumer that ends a fact at a lambda reads the record: the
   lambda exit, the effects of an expression, and the loop summary.
   A LIR verifier or a text form that prints a capture does not
   print the fact.

### 377.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected with S011 at each read after a lambda.
2. **An accept entry**,
   `corpus/accept/a530-fact-after-a-staying-lambda-that-reads.ts`,
   `js-comparable: yes`: the first four rows of the table, each in
   a function of its own with output for a null and for a non-null
   value; a nested staying lambda that reads; `map` and `reduce` as
   the built-in. The golden is checked by hand.
3. The reject entry `r577` (the last row) stays S011.
4. Unit tests, each with a control of the same shape that gives the
   other result:
   - rule 1: each row; a write in a nested staying lambda (S011);
     a write in the lambda of another binding (accepted); a path
     store of a value type binding in the lambda does not end a
     fact of another binding;
   - rule 2: a loop with a staying lambda that reads, and the same
     loop with a lambda that writes (S011);
   - rule 3: a lambda body with a write after the lambda keeps no
     fact (the second row with a member read in the lambda, S011;
     `tsc` TS18047).
5. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it (design invariant 5).
6. The texts that state the rule are correct: the language
   reference and the tutorials, where they state that a fact ends
   at a callback.
7. Each other accept entry keeps its golden, and the LIR text
   snapshot does not move.
8. `tools/gate.sh full` passes.

### 377.3 Sections this one amends

- §374 rule 8: rules 1 and 2.
- §376.6 item 1, the first form, closes.
