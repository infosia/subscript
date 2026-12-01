<!-- §372 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 372. A captured binding keeps its narrowing in the lambda

*(Added 2026-12-01.)* Origin: `specs/tracking/backlog.md` item 45
(§371.6 item 2).

Problem, measured at `ecbc275c` with `tsc` 5.9.2 and the options of
`tsconfig.json` (`class A { x: i32 = 1; }`, `mk()` returns
`A | null`):

| Program | This checker | `tsc` |
|---|---|---|
| `function f(x: string \| null) { if (x !== null) { const g = (): string => x + "!"; } }` | S100 | accepts |
| `function f(x: string \| null) { if (x === null) { return; } const g = (): string => x + "?"; }` | S100 | accepts |
| `function f(xs: string[], pre: string \| null) { if (pre === null) { return xs; } return xs.map((s: string): string => pre + s); }` | S100 | accepts |
| `let y = x; if (y !== null) { const g = (): string => y + "!"; }` with no assignment to `y` | S100 | accepts |
| `let a: A \| null = new A(); const g = (): i32 => a.x;` with no assignment to `a` | S011 | accepts |
| `function f(a: A \| null) { if (a === null) { return 0; } const g = async (): Promise<i32> => a.x; }` | S011 | accepts |
| `function f(a: A \| null) { if (a === null) { return 0; } const g = (): i32 => { const h = (): i32 => a.x; return h(); }; }` | S011 | accepts |
| `const x: string \| null = "c"; if (x !== null) { const g = (): string => x + "!"; }` | accepts | accepts |
| `function f(a: A \| null) { const g = (): i32 => a.x; }` | S011 | TS18047 |

1. **The cause is the entry of a lambda body.** It keeps a fact only
   for a `const` local (§162 rule 4). §371 lets a lambda capture a
   parameter and a `let` with no assignment, and the entry drops the
   facts of each.
2. **The third row is a usual form**: a function tests a nullable
   parameter one time and then uses it in a callback of `map`,
   `filter`, or `forEach`.
3. **The value does not change.** A binding with no assignment has
   one value from its declaration to the end of its scope. A fact
   that holds where the lambda is created holds at each call of the
   lambda.
4. **A prototype with the predicate of §371 rule 3 at the entry**
   accepted the first seven rows. The development tier printed the
   correct value for each of the six rows that have no async arrow.
   The prototype is reverted.

### 372.1 Rules

1. **A lambda body starts with each fact of the point where the
   lambda is created, for a binding that the lambda captures by
   value** (§371 rule 3): a `const` local, or a parameter or a `let`
   that has no assignment. The fact must narrow the whole value of
   the binding (§162 rule 4).
2. **One predicate of the checker decides the two questions**: if a
   lambda captures the binding by value, and if the lambda keeps the
   fact. The capture check and the lambda entry call it.
3. **The rule applies to each lambda form**: a sync lambda, an async
   arrow, and a lambda in a lambda.
4. **A binding with an assignment does not change.** The capture is
   S009 (§371 rule 7).
5. **A fact of a path through a field does not change** (§162 rule
   4, C17).
6. **No lowering changes.** The captured value has the declared type
   of the binding, as for a `const` local.
7. **The three tiers agree.**

### 372.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 is
   rejected with S100 or S011 at each of the first seven rows.
2. **An accept entry**,
   `corpus/accept/a524-narrowing-of-a-captured-binding.ts`,
   `js-comparable: yes`. It has the first seven rows of the table,
   each in a function of its own, with output for a null argument
   and for a non-null argument where the row has a parameter. The
   async row prints the result of an `await`. The golden is checked
   by hand.
3. **A reject entry**,
   `corpus/reject/r573-captured-parameter-without-a-null-test.ts`:
   the last row of the table gives S011. The header states what
   `tsc` does, measured.
4. Unit tests, each with a control of the same shape that gives the
   other result:
   - a parameter and a `let` for a test in an `if`, for an early
     return, and for a fact of a declaration with a non-null value;
   - the same lambda with no test (S011, the control);
   - a binding with an assignment after the lambda: S009 is in the
     diagnostics;
   - a fact of a field path of a captured parameter is not kept;
   - a test of rule 2 that reads the two results from programs: for
     a parameter, a `let`, and a `const`, with and without an
     assignment where the form permits one, the capture is accepted
     if and only if the fact is kept.
5. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it (design invariant 5).
6. The texts that state the old rule are correct: the language
   reference and the tutorials, where they tell the reader to copy a
   parameter into a `const` for a null test. The report lists each
   `collisions.md` row that states the old rule, for the contract
   owner.
7. Cost: one accept entry with no loop, and unit tests that run the
   checker in the test process.
8. `tools/gate.sh full` passes.

### 372.3 Sections this one amends

- §162 rule 4: the binding kinds.
- §371.4, the third item, and §371.6 item 2 close.

### 372.4 Not in this section

- A fact of a binding with an assignment before the lambda and none
  after it. `tsc` keeps it; the capture is S009 here.
- A fact of a field path.

### 372.5 Phase Review

Form.

- One predicate states that a lambda captures a binding by value
  (`Local::captured_by_value`, `compiler/src/check/lookup.rs`). The
  capture check and the lambda entry
  (`compiler/src/check/expr/lambda.rs`) call it.

Measured.

| Item | Result |
|---|---|
| `a524` at the contract pin | 7 diagnostics, one for each row: S100 at 4 rows, S011 at 3 rows |
| `a524` after | Equal output in the development tier, the ship tier, and `node`; the golden is correct by hand |
| `r573` | S011 at line 11; `tsc` 5.9.2 gives TS18047 at the same place |
| `tsc` 5.9.2 on `a524` | Accepted |
| The assignment forms of the review: a destructuring assignment of an array and of an object, `??=`, an assignment in a nested lambda, in a nested function, and in a default lambda, the update of a `for`, an assignment in a `while` body | S009 for each; the fact is not kept |
| A binding of the same name in the lambda: a parameter, a destructured parameter, a parameter with a default, a `let`, a `const`, a parameter of a nested function | S011; the fact of the outer binding does not apply |
| The other accepted forms of the review: a `for…of` variable, a `let` of a loop body with lambdas called after the loop, a `catch` binding, a default value that reads the narrowed parameter, a parameter of an outer lambda, a generic `T \| null` parameter, a method and a constructor parameter, a fact of a `while` exit, a lambda that is returned | Accepted here and by `tsc`; correct output in the development tier |
| A parameter with a non-null default and no test | S011; `tsc` gives TS18047 |
| The test file `captured_binding_narrowing` | 4 tests, 48 checker calls, 0.06 s; 3 tests fail at the pin |
| The LIR text snapshot | Moved: the block of `a524` only (an entry with an async function) |

Phase Review (a subagent with no context): no CRITICAL, no MAJOR,
1 MINOR, fixed: two cost lines of the test file had a wrong count.
The review found no form that this checker accepts and `tsc`
rejects.

`tools/gate.sh full` on the tree before this record:

```text
gate full 66e1d3cffb1fc5d3481551a1cbf5bad2e207c975 dirty:10 debug 4392/0/10 release 4369/0/10 skips 2/0 clippy 4/10/13 goldens-moved 1 exit 0
```

`tools/hygiene.sh`: exit 0.

### 372.6 Open

1. The interpreter run of `a524` is the run of the gate. The review
   did not run it alone.
2. The items of §372.4.
