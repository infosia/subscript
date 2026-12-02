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
