<!-- §371 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 371. A lambda captures a binding that has no assignment

*(Added 2026-12-01.)* Origin: `specs/tracking/backlog.md` item 16,
and the owner decision of 2026-12-01 on collision C5: a binding
with no assignment after its declaration is captured as a `const`
is.

Problem, measured at `ce887fd9` with `tsc` 5.9.2 and the options of
`tsconfig.json`:

1. **A lambda cannot capture a parameter.**
   `function make(step: i32): () => i32 { return (): i32 => step *
   2; }` gives ``error[S009]: lambda captures `step`, which is not
   a `const` local``. `tsc` accepts it. A parameter has no `const`
   form, so the only accepted program copies it into a `const`.
2. **A lambda cannot capture a `let` that the function never
   assigns.** `let base = 10; const f = (): i32 => x + base;` gives
   the same S009.
3. **An async arrow has the same two results**, with the message
   ``async arrow captures mutable `n`; copy it into a `const`
   first, or use a class with a field``.
4. **The reason of C5 does not apply to those bindings.** C5
   captures a `const` by value, because its value does not change:
   the copy and the binding are equal at each read. A parameter or
   a `let` with no assignment has the same property.
5. **A binding with an assignment does not have it.** `let n = 0;
   const f = (): i32 => n; n = 5; return f();` gives 5 in `node`. A
   copy at the lambda gives 0.

### 371.1 Rules

1. **An unassigned binding is a parameter or a `let` local that no
   assignment names after its declaration.** An assignment is `=`,
   a compound assignment, `++`, and `--`, with the binding as its
   target, at any place of the function that declares the binding:
   before or after a lambda in source order, in a loop, and in the
   body of a lambda at any depth. The initializer of a `let` is not
   an assignment. A `let` with no initializer is not an unassigned
   binding.
2. **The fact is by binding, not by name.** An assignment to a
   local that hides a binding does not change the fact of the
   hidden binding.
3. **A lambda captures an unassigned binding as it captures a
   `const` local** (C5): by value, at the evaluation of the lambda.
   The rule applies to a synchronous lambda and to an async arrow,
   with the stack environment or the owned environment that the
   lambda has today (§181, §274).
4. **Each rule of a `const` capture applies**: a counted capture
   (§175, §181 rule 3), a capture of an array element (§331), a
   Context-affine value, a `TaskGroup`, a worker entry (§362 rule
   5), and a C callback (§274 rule 5).
5. **The kinds of parameter are**: a parameter of a function, a
   method, a constructor, a lambda, a generator, and an async
   function, with or without a default.
5a. **A lambda literal that is the result of a default value owns
   its environment** (§274 rule 1). A default is evaluated in a
   function of its own, and the lambda leaves that function as its
   result. The rule applies to the default of each parameter kind
   of rule 5, and to each capture: a parameter of the same
   parameter list, and a binding of an enclosing function. The cost
   is one allocation for each evaluation of the default (§274 rule
   4). A lambda that the default only calls keeps its stack
   environment. Measured at the pin, in the ship tier: for `const
   m = 4; const a = (k: i32, g: () => i32 = (): i32 => m * 10):
   i32 => g() + k;`, the calls `a(2)`, `a(5)`, a call of another
   function, `a(7)`, `a(9)` give `42 45 8 47 9`, and `node` gives
   `42 45 8 47 49`. *(Corrected 2026-12-01 after the second Phase
   Review: with no call between, the pin gives the correct
   values.)*
5b. **A default stays an assignment** (§118 rule 4a). A function
   value that exists before the default, and that the default gives
   as its result (`again: () => i32 = cb`), keeps its environment:
   the function of the default gives back the value that it got,
   with no copy of the environment. Measured at the pin, in the
   ship tier: for `function twice(cb: () => i32, again: () => i32 =
   cb)`, a method that calls `twice((): i32 => this.n)`, with a
   call of another function before a second call, gives a wrong
   value (15 where `node` gives 8). The program of the test
   `a_default_that_names_a_function_value_gives_it_back_in_three_tiers`
   stops with a memory fault there. The two other tiers print the
   correct values. *(Corrected 2026-12-01 after the second Phase
   Review: the first text did not name the program.)*
6. **The binding of a `for…of` with `let`, and the binding of a
   `catch`, follow rule 1.** The counter of a `for` statement has an
   assignment in its update, so it is not an unassigned binding.
7. **A capture of a binding with an assignment stays S009.** The
   message names the binding and states that the function assigns
   it. Its first related position, or its text, gives the line of
   one assignment. The sites are the three sites of today
   (`ParameterCapture`, `MutableLocalCapture`, `AsyncArrowCapture`).
8. **The diagnostic does not depend on the order** of the lambda
   and the assignment in the source.
9. **A program that the checker accepted before this section has
   the same output.**
10. **The three tiers agree.**

### 371.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 is
   rejected with S009 at each capture.
2. **An accept entry**,
   `corpus/accept/a523-capture-of-an-unassigned-binding.ts`. It
   prints the result of each form:
   - a lambda that a function returns, with a captured parameter;
   - a lambda in a `for…of` body that captures a parameter, an
     unassigned `let`, and the loop `const`;
   - a callback of `forEach` and of `map` that captures a
     parameter;
   - an async arrow that captures a parameter, a `string`
     parameter, and an unassigned `let`, called after an `await`;
   - a method and a constructor whose lambda captures a parameter;
   - a lambda that captures a parameter of an enclosing lambda;
   - a lambda that captures a parameter with a default;
   - a default value of a function, a method, and a constructor
     that is a lambda with a capture of an earlier parameter (rule
     5a), called with and without the argument;
   - a default value of a lambda parameter that is a lambda with a
     capture, called four times;
   - a default value that names an earlier parameter of a function
     type (rule 5b), with a capturing lambda as the argument;
   - a local of an inner block that hides an assigned local of the
     same name (rule 2).
   The golden is checked by hand. The entry is `js-comparable:
   yes`.
3. **The reject entries of the three sites show an assignment.**
   `r379` and `r398` have no assignment today, so each gains one
   (`n = 8` after the arrow) or moves to the accept side. `r403`
   stays. A new reject entry,
   `corpus/reject/r572-capture-of-an-assigned-parameter.ts`: a
   lambda that captures a parameter, with `k += 1` after the
   lambda. Each header states what `tsc` does, measured.
4. Unit tests, each with an unassigned control in the same test:
   each assignment form of rule 1; an assignment before the lambda,
   after it, in a loop, and in a nested lambda; a `let` with no
   initializer; rule 2 in the two directions (the hidden binding is
   assigned; the binding that hides is assigned); rule 6 for each
   binding kind; rule 8.
5. Unit tests of rule 4, each with the `const` form as its control:
   a counted parameter in an escaping lambda, a parameter in a
   worker entry arrow, a capture that reaches a C callback.
6. A test of the value: for a parameter and an unassigned `let` of
   each of an `i32`, an `f64`, a `string`, a class instance, an
   array, and a function value, the output of a capturing lambda is
   equal in the three tiers. One test with a collection while an
   owned environment holds a captured parameter of a reference
   type.
7. The tests that compare a rejection class with `tsc` record each
   changed message and each changed example. The "TypeScript
   accepts" block of each of the three sites shows a form with an
   assignment, which the checker rejects after this section.
8. The texts that state the capture rule are correct: the language
   reference, the tutorials, and the generated documents. The
   report lists each `collisions.md` row that states the old rule,
   for the contract owner.
9. A test of rule 9: each accept entry of the corpus keeps its
   golden.
10. Cost: one accept entry with no loop above 8 turns. The report
    states the time of the checker on the largest corpus entry at
    the pin and after.
11. `tools/gate.sh full` passes.

### 371.3 Sections this one amends

- Collision C5, the second item: a lambda captures a `const` local
  or an unassigned binding, by value.
- §181 rule 1: a parameter and an unassigned `let` are captured.
- §274 rule 3: the same.
- C24 row 36 keeps the forms with an assignment.
- §274 rule 1: the result of a default value is a place where a
  lambda literal leaves its function (rule 5a).

### 371.4 Not in this section

- A capture of a binding with an assignment. A lambda that stays in
  its function can read the stack slot; an async arrow and a lambda
  that leaves need a shared cell.
- A capture of `this` by an async arrow (§167 rule 9).
- A narrowing of a captured unassigned `let` inside the lambda. It
  keeps the rule of today.
- A handle result of `map`.

### 371.5 Phase Review

Form.

- The assignment fact of a binding comes from the parse
  (`compiler/src/parse/assignment.rs`). It reads the write
  references of the semantic model of the parser, by symbol. A
  local of the checker holds the fact (`Local::assignment`): no
  assignment, an assignment with its position, or a `let` with no
  initializer.
- The capture decision is one test (`compiler/src/check/lookup.rs`):
  a `const` local or a binding with no assignment is captured by
  value. The three sites report each other binding.
- A lambda literal in the result of a default value is a start
  point of the ownership pass of §274 (`default_lambdas`,
  `compiler/src/check/capture/blocks.rs`). A call of a named lambda
  holds a copy of its defaults, and a pass gives each copy the
  ownership of its source (`sync_default_copies`).
- A function value that reaches a `return` is assigned with no copy
  of its environment (`returned_function_values`,
  `codegen/src/lir_types.rs`), in the C emitter and in the
  development tier.
- The LIR verifier reports a function that returns a lambda whose
  stack environment is in the frame of that function
  (`codegen/src/lir/verify_returned_closure.rs`). The environment
  kind comes from the checker, and the return comes from the flow
  of the LIR. The three tiers start from the verified LIR.

Measured.

| Item | Result |
|---|---|
| `a523` at the first contract pin | 14 diagnostics, each S009 |
| `a523` after | Equal output in the three tiers and in `node`; the golden is correct by hand |
| `r379`, `r398` with no assignment | Accepted after the section; each has `n = 8` after the arrow now, and gives S009 with the line |
| `r403`, `r572`, and the example of each of the three sites under `tsc` | Accepted |
| Each assignment form of the first review (`=`, compound, `++`, `--`, `&&=`, `\|\|=`, `??=`, a swap by array pattern, a `for…of` head, in `try`, `switch`, a loop, a nested lambda at depth 2, a default of an inner arrow) | S009 with the correct line |
| Shadowing in each direction; a `let` of a loop body called after the loop; a `catch` binding; a parameter of a function, a method, a static method, a constructor, a getter, a setter, a lambda, a generator, an async function, and an async arrow; a held handle with a collection | Development tier, ship tier, and `node` are equal |
| A `@ValueType` parameter with a field store after the capture | Equal in the two tiers, and equal to the `const` form |
| The rules of §175, §331, §118, §362, and a C callback for a parameter and for a `let` | The results of the `const` form |
| A default that is a lambda with a capture, for each parameter kind, four calls with other calls between: before rule 5a | The ship tier gives wrong values (`15 100 0 99 0` for the first program) |
| The same, after | The three tiers and `node` are equal (`15 107 8 8 0`) |
| `twice(cb, again = cb)` with a `this` capture: the first rule 5a change | S009; the pin accepts it |
| The same, after | Accepted; `10` in the three tiers; the argument keeps its stack environment |
| The emitted C of 397 accept entries, the pin against the tree | Equal for 396; `a432` has 4 lines of a `null` function value |
| 100,000 and 2,000,000 calls of a function with a default lambda, with collections | The maximum resident size is equal |
| The pass of the returned values on a `switch` of 3,000 cases (`emit`, debug): the first form, the final form, no pass | 9.12 s, 7.36 s, 7.40 s |
| `check` on `a149` (681 lines), mean of 20 runs, the pin and after | 40.0 ms and 40.9 ms |
| The verifier rule on the corpus, the trap entries, the warn entries, and the examples | No finding; its control builds a default lambda with a stack environment and gets the finding |

The LIR text golden moves for `a523`. No other golden moves.

The implementation round stopped one time: a default lambda that
captures an earlier parameter gave a wrong value in the ship tier.
Rule 5a is the answer.

Phase Review, first (a subagent with no context, with a build of the
pin): no CRITICAL, 2 MAJOR, 4 MINOR. The two MAJOR findings were in
the first change for rule 5a.

- MAJOR, fixed. The default of a lambda parameter kept a stack
  environment. The copy of the defaults at a call of a named lambda
  did not get the ownership. A part of the class was at the pin.
- MAJOR, fixed. The first change made each default an escape of
  §118, so a program of the pin was rejected and another got an
  allocation. A default is an assignment again (rule 5b).
- The round for the second finding measured the fault of rule 5b at
  the pin. The copy of an environment at each assignment of a
  function value was in the two production tiers.
- MINOR, fixed: the header of `r403`, the text for a `let` with no
  initializer, one row of the tutorial, and two example comments.

Phase Review, second (a subagent with no context, on rules 5a and
5b, with builds that switch each rule off): no CRITICAL, no MAJOR,
4 MINOR. Fixed: the quadratic pass, the verifier rule that the
review proposed, and the two measured texts of this contract. Open:
§371.6 item 1.

`tools/gate.sh full` on the tree before this record:

```text
gate full 842213b99dd4bce49cf8620b29c864b67a36fb19 dirty:62 debug 4388/0/10 release 4365/0/10 skips 2/0 clippy 4/10/13 goldens-moved 1 exit 0
```

`tools/hygiene.sh`: exit 0.

### 371.6 Open

1. The development tier shows no wrong value if rule 5a or rule 5b
   breaks: its frame is not used again before the read. The
   verifier rule holds rule 5a for each tier. For rule 5b the ship
   tier is the only witness.
2. *(realistic)* A captured unassigned parameter keeps no
   narrowing inside the lambda (§371.4): `if (x !== null) { const
   g = (): string => x + "!"; }` for a parameter `x: string | null`
   is S100, and the message gives no hint to copy `x` into a
   `const`. `tsc` accepts it. The lambda entry drops the facts of
   each binding that is not a `const`.
3. A default lambda that captures `this` stays S009. Its reason
   text states that the default runs outside the frame of the
   method. With rule 5a the lambda owns its environment, so the
   reason needs a new check.
4. A getter that returns a function value cannot be called
   (`h.g()` is S100). The pin has the same result. `tsc` accepts
   it.
5. The items of §371.4.
