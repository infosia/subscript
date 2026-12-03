<!-- §388 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 388. An array of handles holds their await

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 48
(§373.6 item 2), a review of the backlog at `2b1d3b01`, and the
owner decision of 2026-12-03: each form that builds an array of
handles has the rule of `push`.

Problem, measured at `a40e9761` with `tsc` 5.9.2 (`async function
job(n: i32): Promise<i32>`). No program awaits the array. `tsc`
accepts each row.

| Program | This checker |
|---|---|
| `const hs: Promise<i32>[] = []; hs.push(job(1));` | accepts |
| `const hs = [1, 2].map((x: i32): Promise<i32> => job(x));` | accepts |
| `const hs: Promise<i32>[] = [job(1), job(2)];` | S013 |
| A function that returns an array that `push` fills, and a caller that drops the result | S013 |
| A function that returns `[job(1)]`, and a caller that awaits `Promise.all` of it | accepts |

1. **The three forms that build an array of handles have two
   results.** §373 rule 9 gives the result of `map` the rule of an
   array that `push` fills: the array holds the await of each
   handle, and a program that drops the array is accepted.
2. **An array literal of handles and a returned array have the
   other rule**: S013 "an async handle is dropped without any await
   of its completion".
3. **A dropped handle with no array stays S013** (`job(1);` as a
   statement).

### 388.1 Rules

1. **An array literal holds the await of each handle in it**, as an
   array that `push` fills does (§373 rule 9). A program that drops
   the array is accepted.
2. **A function that returns an array of handles gives the await of
   each handle to its result.** A caller that drops the result is
   accepted.
3. **A handle that is in no array keeps its rule**: a call of an
   async function that the program drops is S013.
3a. **An array literal that is an operand of a conditional (`?:`,
    `??`, `&&`, `||`) holds the await only of the handles that its
    arm makes.** A handle that a binding holds and that the literal
    of one arm names has the selection rule of §317: if no other
    path holds it, it is S013. `const a = c ? [p] : [q];` with no
    other use of `p` and `q` is S013, as `const a = [c ? p : q];`
    is.
4. **Each other position that holds a handle keeps its rule**: a
   field, a `Map`, a `Set`, and a nested array.
5. **No lowering changes.** A dropped array of handles has the run
   time of the array that `push` fills: each task runs, and the
   three tiers agree.

### 388.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected with S013.
2. **An accept entry**,
   `corpus/accept/a538-an-array-of-handles-that-the-program-drops.ts`,
   `js-comparable: yes`: the first four rows of the table, with
   jobs that print, and a `main` that gives the tasks the steps to
   end; an array literal that is awaited later; a returned literal
   that is awaited. The golden is checked by hand and against
   `node`; the order of the lines is the order of the host steps.
   If the order differs from `node`, the entry is `js-comparable:
   no` with the collision that names the order of the tasks.
3. **The reject entry of a dropped handle stays S013.** The round
   names it, or adds `r603` (`job(1);` as a statement in an async
   `main`).
4. Unit tests, each with a control of the same shape that gives the
   other result: rule 1 (a literal of one and of two handles; a
   literal in a `const` and as a statement); rule 2 (a returned
   `push` array, a returned literal, a returned `map` result, each
   dropped by the caller); rule 3; rule 3a (each operator of the
   rule, with a control where each binding is in each arm); rule 4
   for a nested array. Each control differs from its row only in the
   fact under test.
5. A test of the three tiers: the dropped literal and the dropped
   returned array, with jobs that suspend before they end, with the
   count of the tasks at the exit equal to that of the `push` form.
6. Each other accept entry keeps its golden. The LIR text snapshot
   moves only for the new entry.
7. `tools/gate.sh full` passes.

### 388.3 Sections this one amends

- §373.6 item 2 closes.

### 388.4 Not in this section

- A handle in a field, a `Map`, or a `Set` that the program drops.
