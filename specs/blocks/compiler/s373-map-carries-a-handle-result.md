<!-- §373 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 373. `map` carries a handle result

*(Added 2026-12-01.)* Origin: `specs/tracking/backlog.md` item 16,
the first form.

Problem, measured at `c3c03755` with `tsc` 5.9.2 and the options of
`tsconfig.json` (`async function dbl(x: i32): Promise<i32>`,
`const xs: i32[]`).

1. **`map` with a callback that returns a handle is rejected.** Each
   of these is S014 "`map` cannot carry a counted callback result"
   (§171 rule 5a), and `tsc` accepts each:
   `xs.map(async (x: i32): Promise<i32> => (await dbl(x)) + k)`,
   `xs.map((x: i32): Promise<i32> => dbl(x))`, and `xs.map(dbl)`.
2. **The form is the usual one for work in parallel**:
   `await Promise.all(xs.map(async …))`.
3. **The loop form runs today**: `const jobs: Promise<i32>[] = [];
   for (const x of xs) { jobs.push(dbl(x)); }`.
4. **Two checks of the checker reject the form**: the callback shape
   check (`RejectionSite::ArrayMapAsyncResult`) and the element kind
   check of the `map` result.
5. **The lowering has two defects for a counted result.** A
   prototype with only the two checks open gave the correct output
   and these counts of tasks that stay at the exit (interpreter,
   development tier, ship tier):

   | Program | Tasks | Control with `push` |
   |---|---|---|
   | The three calls of problem 1, each result in `Promise.all` | 9/9/9 | 0/0/0 |
   | A sync callback that throws at the second element, in a `try` | 1/1/1 | 0/0/0 |

   - The first cause: the result array of the `map` loop is not a
     fresh owner, so its binding acquires a second count.
   - The second cause: the result array has no holder at an exit by
     an exception.
   - **The LIR verifier reported neither defect.**
6. **Two more faults of the lowering.** A direct call of an async
   callback has a signature that the LIR verifier rejects. A `map`
   with a function value callback goes to a runtime helper that has
   no element kind for a handle.
7. **A prototype of about 60 lines closed the four items**, with no
   change of a tier or of the runtime. On 25 variants it gave the
   output of `node` and 0/0/0 tasks. The variants where a handle
   fails with no observer trap as their `push` controls do (§116.1
   rule 4). The prototype is reverted.

### 373.1 Rules

1. **`map` accepts a callback whose result is a handle
   `Promise<T>`**, for each `T` that a handle can have. The result
   of the call is a `Promise<T>[]`.
2. **The receiver element is not counted.** The receiver is a
   dynamic array or a `FixedArray`.
3. **The callback is a lambda, an async arrow, a named function, or
   a function value.**
4. **Each callback result moves its count into the result array.**
   The array holds each handle as an array of §171 rule 5 holds an
   element.
5. **The result array is a fresh owner.** A binding, an argument,
   and a `return` take its count with no second count. A result
   that the statement discards is released at the statement (§171
   rule 5).
6. **An exit by an exception releases the result array and each
   handle in it.**
7. **A `map` with a counted result has one lowering**, the inline
   loop, for each callback form of rule 3. It calls no runtime
   helper that needs an element kind.
8. **The LIR verifier reports each defect of problem 5**: a counted
   array that a loop of this section makes and that a binding
   acquires again, and a counted result array with no holder at an
   exit by an exception. The check follows the form of §171 rule
   9. If the LIR does not carry a fact that the check needs, the
   round stops and reports it (core principle 8).
9. **The result follows the rule of an array that `push` fills**,
   also for a result that the program does not await.
10. **Each other position of §171 rule 5a stays rejected**: a
    counted receiver element, a counted callback parameter, a
    callback result that is a counted array or a `FixedArray` of
    counted values, a `Generator` result, `flatMap`, the
    accumulators of `reduce` and `reduceRight`, and each other
    callback method.
11. **The site `ArrayMapAsyncResult` has no program**, so it and
    its texts are deleted.
12. **The three tiers agree.**

### 373.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected with S014 at each `map` call.
2. **An accept entry**,
   `corpus/accept/a525-map-with-a-handle-result.ts`,
   `js-comparable: yes`: the three calls of problem 1; an async
   arrow that captures a `const` and one that captures a parameter
   with no assignment; `Promise.all(xs.map(async …))` with no
   local; a `Promise<void>`, a `Promise<string>`, and a handle of a
   class instance; an empty receiver; a `FixedArray` receiver; a
   function value callback; a handle that rejects, with the
   `Promise.all` in a `try`. The golden is checked by hand.
3. **A test of the task count in the three tiers**, with the method
   of the §171 count tests. Each row has its `push` control and
   requires zero tasks: the rows of problem 5; a result that the
   statement discards; a result that the program binds and does not
   await; a callback that throws at the second element; a result
   that a function returns; a `map` in a loop of two passes. The
   test states its cost.
4. **Unit tests of rule 8.** Each test builds the violating LIR
   form by hand and reads the message. Each has a control that the
   verifier accepts.
5. **Unit tests of rule 10**, one for each position, each with the
   accepted form of rule 1 as its control. The reject entry `r387`
   and the witness of the counted array result keep their
   diagnostic.
6. **The rejection tables are total** (§154): the site of rule 11
   is deleted with its witness, its example, and its language
   reference row. The tests that pin the old rule move to the new
   rule.
7. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it (design invariant 5).
8. The texts are correct: the language reference, the tutorials,
   and the examples that show the loop form as the only form. The
   report lists each `collisions.md` row that states the old rule,
   for the contract owner.
9. Cost: one accept entry with no loop of more than three passes.
   The test of item 3 states its wall time; it builds one C program
   for each row or less.
10. `tools/gate.sh full` passes.

### 373.3 Sections this one amends

- §171 rule 5a: the callback result of `map` and its method result,
  for a handle.
- §181 rule 8 is deleted.

### 373.4 Not in this section

- Each position of rule 10.
- `Promise.all` over a handle of a counted array (§166).
- A hot reload while a callback frame of the `map` waits.

### 373.5 Phase Review

### 373.6 Open
