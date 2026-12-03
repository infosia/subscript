<!-- §387 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 387. A const lambda that its function only calls stays in the function

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 16,
the first part (§374.4, the first item).

Problem, measured at `6006c94f` with `tsc` 5.9.2 and `node`
24.22.1. `tsc` accepts each row.

| Program | This checker | `node` |
|---|---|---|
| `let n: i32 = 0; const bump = (): void => { n += 1; }; bump(); bump(); return n;` | S009 | 2 |
| The call of `bump` in a loop, and in a callback of `forEach` | S009 | 4, 2 |
| `const add = (d: i32): i32 => { n += d; return n; };` with a result | S009 | 10 |
| A recursion of the lambda | S009 | 4 |
| A lambda that stores a field of a value type binding | S009 | 2 |
| The same forms in a method, a generator, and an async function | S009 | the value |

1. **A local helper lambda that changes a local of its function is
   a usual form.** §374 has two staying forms: a direct callback
   of a built-in, and a lambda that the program calls at once. A
   lambda in a `const` is not one of them, so a capture of a
   binding with a write is S009.
2. **A `const` whose each use is the callee of a call cannot
   leave.** No value of it goes to an argument, a store, a
   `return`, or a copy.
3. **A prototype** that reads such a lambda as a staying lambda
   gave the value of `node` in the interpreter, the development
   tier, and the ship tier for 19 programs, with no change of the
   lowering: the forms of the table, a parameter of the function, a
   value class receiver, a lambda declared in a loop body, and a
   function value stored through the capture.
4. **The lambda runs at each call, not at its literal.** The
   prototype kept the rules of the literal, and one program showed
   the fault: `let a: A | null = mk(); const clear = (): void => { a
   = null; }; if (a === null) { return 0; } clear(); return a.x;`
   was accepted, and each tier stopped at the read. A fact of a
   binding must end at each call.
5. **`tsc` 5.9.2, measured**: a call of a named lambda does not
   end a non-null fact (it accepts the program of problem 4), does
   not end the null fact (`a = null; set(); if (a !== null) { a.x
   }` is TS2339), and gives no definite assignment (`let x: i32;
   set(); return x;` is TS2454).
6. **The prototype changed each capture of such a lambda to a
   capture by reference**, and 45 tests failed: a binding with no
   later write was a capture by value before, and a counted binding
   is not captured by reference (§374 rule 10).

The prototype is reverted.

### 387.1 Rules

1. **A called lambda is a sync lambda literal that is the
   initializer of a `const` local, where each use of the `const` is
   the callee of a call with no optional mark.** The use is in the
   function that declares the `const`, in a staying lambda of that
   function, or in a called lambda of that function (the lambda
   itself included).
2. **Each other use makes the lambda a lambda of §371**: an
   argument (also of a callback built-in), a value of a store, a
   `return`, a copy, a member read, a template, and a callee in a
   lambda that is not a staying lambda and not a called lambda.
   *(Amended by §399.)* The name as the callback argument of a
   callback built-in is a call at the position of the built-in
   call.
3. **A called lambda is a staying lambda for §374 rules 3, 4, 7,
   10, and 14, and for §375 and §385**: it captures a binding by
   reference where rule 4 of this section selects that, and a
   capture by reference crosses it.
4. **A called lambda captures a binding by value if the binding is
   stable at the start of the literal** (§376 rule 5), as each
   lambda does. It captures each other binding by reference. A
   binding of §374 rule 10 that is not stable is S009.
5. **A write in a called lambda can run at each call.** For §376
   rule 4, such a write is a write in a function that can run
   later: a called lambda is not a lambda that runs at its
   position.
6. **The write set of a called lambda** is each binding with a
   write site in the lambda, and the write set of each called
   lambda that it calls. The checker derives the sets from the
   parse record, with no order of the declarations, in time linear
   in the calls between the lambdas. A staying lambda (§374 rule 1)
   has a write set too: its own write sites and the write set of
   each called lambda that it calls.
7. **A call of a called lambda ends each non-null fact of a
   binding of its write set**, and the loop summary reads the call
   as a store to each (§374 rule 8, §377). A staying lambda ends
   each non-null fact of a binding of its write set at its
   position, by the same rule: §377 rule 1 reads its write set, not
   only the write sites in its body. The literal of a called lambda
   ends no fact. `tsc` accepts a read after the call; the diagnostic has
   the class of a form that `tsc` accepts.
7a. **A call of a called lambda is rejected where a scope between
    the call and a binding of its write set declares the name of
    that binding again.** The effects of the narrowing flow have the
    name of a binding and not its declaration, and the exit of such
    a scope hides the name. The rejection has a site of its own
    with the class of a form that `tsc` accepts; the message names
    the two declarations and gives the form: another name for the
    inner declaration. The parse stage records such a call from the
    scopes; the position of the inner declaration in its scope does
    not change the result.
8. **The null fact follows `tsc`**: a call of a called lambda does
   not end it and does not make it (§378 rule 5).
9. **Definite assignment.** The flow reads the body of a called
   lambda at the literal, from the state at the literal (§374 rule
   9). A store in the body gives no value after a call.
10. **The body starts with the facts of §376 rule 9 and §384**, as
    each lambda body does.
11. **The staying fact does not depend on the order of the
    check.** The decision of rule 1 reads the parse record. Where
    it reads a lambda as a staying lambda of §374 rule 1, the
    check of §376 rule 12 holds it.
12. **A program that the checker accepted before this section has
    the same output.** A capture by value stays a capture by
    value.
13. **The lowering of a group of local lambdas gives each member
    its captures by their kind.** A lambda that calls a `const`
    lambda declared after it receives the captures of that lambda
    (the group of the local lambdas of a function). A capture by
    reference that a member receives is the address of §374 rule 7,
    in the capture record and in the lowering of the group. No other
    lowering changes.
14. **A slot that the environment of a called lambda holds the
    address of lives across each suspension.** In an async
    function and in a generator, the local, and the environment of
    the called lambda, are in the storage of the coroutine frame,
    not of one activation. The LIR verifier reports an address of a
    slot of one activation that is live across a suspension.
15. **The three tiers agree.**

### 387.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected with S009 at each called lambda.
2. **An accept entry**,
   `corpus/accept/a537-a-const-lambda-that-its-function-calls.ts`,
   `js-comparable: yes`: the rows of the table; two called lambdas
   where one calls the other, in each order of the declarations; a
   call in a staying lambda; a lambda declared in a loop body; a
   parameter of the function; a nullable local with a test after
   the call (`clear(); if (a !== null) { … }`); a function value
   stored through the capture and called after; a reader lambda
   that is a called lambda, between two calls of the writer. The
   golden is checked by hand.
3. **Reject entries**, each with its measured `tsc` header
   (accepts): `r600`, the program of problem 4 (S011 at the read);
   `r601`, a called lambda that is also an argument of a function
   (S009). The entries `r574`, `r579`, `r580`, `r581`, and `r597`
   have a `const` lambda with direct calls only: each changes to a
   use of rule 2 (the lambda is returned or is an argument), with
   the same diagnostic.
4. **A test of the three tiers** of its own, with one C build: a
   value class receiver; a generator and an async function with a
   `yield` or an `await` between two calls, where the function
   body does not read the binding after the suspension; a
   collection between two calls; a called lambda that throws after
   a store, with the value after the `catch`; recursion; the group
   forms of rule 13. The program stays inside the reservation of
   §110 with the constants of the pin.
5. Unit tests, each with a control of the same shape that gives the
   other result: rule 1 for each position of a use; each use of
   rule 2; rule 4 (a capture by value in the HIR for a stable
   binding and a counted binding, a capture by reference for a
   binding with a later write, S009 for the variable of a
   `for…of`); rule 5 (a leaving lambda after the last call of the
   writer is S009); rule 6 with a chain of three lambdas and with a
   recursion; rule 7 for a call, a call in a loop, and a call
   through a second called lambda; rule 7a with the inner
   declaration before and after the call in its block, in a loop
   body, and in a called lambda that calls the writer (each
   rejected), and with an inner declaration in a block that does
   not hold the call (accepted, and the read after the block is
   S011); rule 8 with the two programs of
   problem 5; rule 9 with a read before a value (rejected) and
   after it (accepted); rule 11 with a user method of the name
   `forEach` that holds the call.
6. Each test that states the old rule has the new rule and a row
   that stays rejected. The report lists each one.
7. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it.
8. **The rejection tables are total** (§154): each changed message
   and each example shows a form that stays rejected.
9. The texts that state the capture rule are correct: the language
   reference, the tutorials, the examples, and the S009 message of
   a binding with a write (it gives the form of a `const` lambda
   that the function only calls).
10. A test of rule 12: each accept entry keeps its golden, and the
    LIR text snapshot moves only for a new entry with an async
    function or a generator.
11. Cost: the report states the time of `check` on the largest
    corpus entry at the pin and after.
12. `tools/gate.sh full` passes.

### 387.3 Sections this one amends

- §374 rule 1 and §374.4, the first item: the called lambda.
- §376 rule 4: rule 5.
- §374 rule 8 and §377: rule 7.
- Collision C5.

### 387.4 Not in this section

- A `const` lambda as the callback of a built-in by its name
  (`xs.forEach(bump)`).
- A capture by value in a leaving lambda after the last call of
  the writer (rule 5).
- A read in a called lambda of a `let` with no initializer that
  the function assigns after the literal and before the first
  call (rule 9). `tsc` accepts.
- A store in a called lambda as a definite assignment after a
  call. `tsc` rejects it too.
- A lambda that leaves (a shared cell, `backlog.md` item 16).

### 387.5 Phase Review

Form.

- The parse stage records each `const` local with a sync arrow
  initializer, its resolved uses, the lambdas between each use and
  its function, and the direct-argument lambdas that the decision
  assumes are staying lambdas (`compiler/src/parse/called_lambda.rs`).
  A greatest fixed point removes each candidate with a use of rule 2.
  A worklist gives the write set and the called regions of each
  called lambda and of each staying lambda that calls one.
- The capture decision keeps a stable binding by value and takes
  each other permitted binding by reference
  (`compiler/src/check/lookup.rs`, `compiler/src/check/staying.rs`).
- The HIR call has the names of the bindings that the call writes
  (`Call.reference_writes`); the narrowing effects of the call end
  the non-null facts of those names, also in the loop summary
  (`compiler/src/hir/effects.rs`). A staying lambda gives the write
  set of the called lambdas that it calls at its position.
- The parse record holds each call under a scope that declares the
  name of a written binding again; the checker rejects it with the
  site `ShadowedCalledLambda` (rule 7a).
- The group of the local lambdas of a function forwards a capture by
  its kind, in the checker (`compiler/src/check/lambda_group.rs`)
  and in the lowering (`codegen/src/lir/lambda_group.rs`).
- In a coroutine, each local whose address is taken has the storage
  of the coroutine frame (`codegen/src/lir/liveness.rs`). The
  verifier reports an address of an activation slot in a coroutine
  that suspends (`codegen/src/lir/verify_reference_capture.rs`).

Measured.

| Item | Result |
|---|---|
| `a537` at the contract pin | S009 at each of 15 called lambdas |
| `a537` after | 16 lines, equal to `node` 24.22.1 and in the three tiers; correct by hand; `tsc` accepts |
| `r600`, `r601`, `r602` | S011 at the read after the call, S009 at the argument use, S009 at the shadowed call; `tsc` accepts each |
| The six reject entries with a `const` lambda and direct calls only | Each passes the lambda to a function now and keeps its first diagnostic |
| The first review: about 150 programs; the second: about 75 | After the fixes, each accepted program gives the output of `node` in the development and the ship tier; no crash |
| Escapes of the `const`: a member read, an optional call, a template, a copy, an argument, a store, a callback of a user method, a leaving lambda that calls it | S009 for each |
| Coroutines: two generators of one function, a generator dropped early with a collection, a lambda declared in a loop body across `yield`, recursion of an async function | Equal to `node` in each tier |
| A call through a staying lambda (11 built-ins, a lambda called at once, nested lambdas, a chain, a cycle) then a member read | S011 for each |
| The usual helper programs of the review (24) | 21 accepted and equal to `node`; 3 were the first defect below, fixed |
| The emitted C of 124 accept entries with a lambda | Equal to the pin |
| `check` of 1,320 files of the corpus and the examples, against the pin | Differences: `a537`, `r600`, `r602`; the message text of nine reject entries |
| The LIR text snapshot | Moved: the block of `a537` is new |
| `check` of a chain of 300 called lambdas, mean of 5 | 221 ms at the pin, 282 ms after; 9.0 s with the first form of the fixed point |
| `check` of the largest corpus entry, mean of 20 | 12.4 ms at the pin, 12.2 ms after |
| The tests | `compiler/tests/called_lambda.rs`; the three-tier test of this section, one C build, 0.78 s |

The rounds ran on codex, in eleven starts. The stops were: a check
that read a difference older than this section, a measure of the
size of the work, the names of the effects (rule 7a), a rule that
said that no lowering changes (rules 13 and 14), and a program of
the review that is a residual of §387.4.

Phase Review, two rounds (each a subagent with no context).

- First: 2 CRITICAL, 2 MAJOR, 4 MINOR.
  - CRITICAL, fixed. In a generator and an async function, the
    environment of a called lambda held the address of a slot of
    one activation, and after a suspension it pointed into a dead
    activation: `yield fresh(); yield fresh();` gave `t1,t1`, and
    `node` gives `t1,t2`. Rule 14.
  - CRITICAL, fixed. A staying lambda that calls a called lambda
    ended no fact: `[1].forEach((x: i32): void => { clear(); });
    a.x` was accepted, and each tier stopped. Rules 6 and 7.
  - MAJOR, open (§387.6 item 1): a program that `tsc` rejects is
    accepted. The cause is older than this section.
  - MAJOR, not fixed in this section: the first round raised the
    floor of the reservation of §110 for the three-tier test
    program. The reservation grows with the count of lambdas, so
    the floor is the wrong constant; the change is reverted, and the
    test of this section is a test of its own. The reservation is
    item 63 of the backlog.
  - MINOR, fixed: the time of the fixed point (cubic); comments and
    purpose lines.
- Second: no CRITICAL, no MAJOR, 3 MINOR. One is fixed (an index of
  a map in library code; two fields with no doc). Two are open
  (§387.6 items 2 and 3).

`tools/gate.sh full` on the tree before this record:

```text
gate full 4266873106cd868d154595e7106eee7d804a7f78 dirty:133 debug 4510/0/10 release 4487/0/10 skips 2/0 clippy 5/10/13 goldens-moved 1 exit 0
```

`tools/hygiene.sh`: exit 0.

### 387.6 Open

1. *(Closed by §398, 2026-12-04.)* *(realistic)* A list that a called lambda builds through a
   nullable `let head`, and a copy `let cur = head` with a loop over
   it, is accepted; `tsc` reads `head` as `null` and gives TS2339.
   The program runs. The copy class of the null fact is older than
   this section: the same program with a `forEach` callback and the
   same program with no lambda are accepted at the pin.
2. The storage rule of rule 14 is wider than the rule: each local of
   a coroutine whose address is taken has frame storage, also with
   no environment (26 sites in `a526`, 3 in `a529`, 1 in `a525`). The
   output does not change.
3. The verifier rule of rule 14 reads the same predicate as the
   storage rule; it does not test that the address is live across a
   suspension.
4. A chain of 2,000 called lambdas takes 9.5 s, and 7.9 s at the pin
   with lambdas that do not write; the growth is quadratic at the
   pin too.
5. The items of §387.4.
