<!-- §374 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 374. A lambda that stays in its function assigns its bindings

*(Added 2026-12-01.)* Origin: `specs/tracking/backlog.md` item 16,
and the owner decision of 2026-12-01 on collision C5: a lambda that
stays in its function by its syntax can read and assign a binding
of that function.

Problem, measured at `b523b0fc` with `tsc` 5.9.2 and the options of
`tsconfig.json`.

1. **An accumulation in a callback is rejected.** `let acc: i32 =
   0; xs.forEach((x: i32): void => { acc += x; }); return acc;` is
   S009 (§371 rule 7). `tsc` accepts it. A search for a maximum, a
   counter, and a string that grows have the same form.
2. **The lambda of a callback built-in cannot leave.** The built-in
   calls it only during the call. A lambda that the program calls
   at once has the same property.
3. **No lambda body is inline.** Each lambda is a function of its
   own in the LIR, for each tier. The array built-ins call it from
   a loop in the caller or from a runtime operation; `Map.forEach`
   and `Set.forEach` call it through its function value. A sync
   lambda has its environment on the stack, with each capture by
   value.
4. **The LIR has the form for an address.** A prototype put the
   address of the frame slot of the binding in the environment
   (`AddressOfLocal`, `LoadAddress`, `StoreAddress`). For about 30
   programs it gave the output of `node` in the interpreter, a
   reload session of the development tier, and the ship tier, with
   no task at the exit. The programs include each built-in of rule
   2, nested lambdas, a `try` in the callback, an async function
   and a generator as the function, a collection in the callback,
   and a value type.
5. **Three checks of the checker read the old rule.** The prototype
   showed each:
   - **Narrowing.** A store in a lambda body ends no fact outside
     it. `let a: A | null = new A(); xs.forEach((): void => { a =
     null; }); a.x` needs S011. `tsc` accepts it, and `node` stops
     at the read.
   - **Definite assignment.** The flow does not go into a lambda.
     `let x: i32; [1].forEach((v: i32): void => { print(`${x}`); });
     x = 1;` printed `0` in each tier.
   - **A handle.** `last = job(x)` in a callback gives S013 "async
     handle is dropped": the store to a binding of the function is
     not a transfer for the flow of the lambda.
6. **`tsc` rejects one form**: a compound assignment or an update
   of the variable of a `for…of` in a lambda (`for (let k of ks) {
   xs.forEach((x: i32): void => { k += x; }); }`, TS2454). The
   prototype accepted it.
7. **`tsc` rejects a read after the call for a `let` with no
   initializer**: `let x: i32; xs.forEach((v: i32): void => { x =
   v; }); print(`${x}`);` is TS2454.

8. **`tsc` does not see a store in a callback.** `let a: A | null
   = null; xs.forEach((v: i32): void => { a = new A(); }); if (a
   !== null) { return a.x; }` is TS2339 "Property 'x' does not
   exist on type 'never'": the type of `a` at the test is `null`.
   The same holds for `a = null;` before the call and `if (a ===
   null) { return 0; } return a.x;` after it. The form is the
   usual search in a callback. The cause is older than this
   section: `let a: A | null = null; if (a !== null) { a.x }` is
   accepted here and is TS2339. `tsc` accepts each use of `a` that
   is not a member use (`return a;`, an argument).
9. **The form that `tsc` users write is not in the subset**: `let a
   = null as A | null;` is S100.
10. **A function value that a callback stores in a binding of the
    function leaves the frame of the callback.** `let f: () => i32
    = (): i32 => 0; xs.forEach((x: i32): void => { const y: i32 = x
    * 100; f = (): i32 => y; }); f()` gave 700 in the interpreter
    and the ship tier and 591695120 in the development tier, with
    the first implementation of this section. With a captured
    class instance and a collection, the ship tier stopped with a
    memory fault. The environment of the stored lambda was in the
    frame of the callback.

The prototype is reverted.

### 374.1 Rules

1. **A staying lambda is a sync lambda literal in one of two
   positions**:
   - the callback argument of a callback built-in, written directly
     in the call;
   - the callee of a call, written directly (a lambda that the
     program calls at once).
2. **The callback built-ins are the instance methods that take a
   callback and call it only during the call**: each such method of
   an array and of a `FixedArray`, and the `forEach` of `Map` and
   of `Set`. The checker derives the set from its method table. A
   test compares the set with the callees that run script code
   (`Callee::runs_script`) and states each difference.
3. **A staying lambda captures a binding that has an assignment by
   reference.** It can read it and assign it. The assignment can be
   in the lambda, in the function, or in the two.
4. **A capture by reference crosses only staying lambdas.** If a
   lambda that is not a staying lambda is between the binding and
   the use, the capture is S009, as today.
5. **A binding with no assignment is captured by value**, as today
   (§371 rule 3).
6. **An assignment in a staying lambda is an assignment of the
   binding** for each other lambda (§371 rule 7).
7. **The form**: the capture record of the HIR states that the
   capture is by reference. The environment holds the address of
   the frame slot of the binding. A nested staying lambda receives
   the same address.
8. **Narrowing.** A fact of a binding that a lambda captures by
   reference ends at the lambda, and the lambda body starts
   without it. The loop summary (§162 rule 3) reads the lambda as a
   store of a nullable value to each such binding. A fact that the
   body makes holds in the body by the rules of a function body.
9. **Definite assignment.** The flow reads the body of a lambda
   that captures by reference from the state at the lambda. A read
   of a binding with no value in that state is the diagnostic of a
   read before an assignment. A store in the body does not reach
   the state after the call.
10. **These bindings are not captured by reference** (S009):
    - the variable of a `for…of` (problem 6);
    - a binding of a counted type (§171; problem 5, the third
      item).
10a. **The variable of a `for…of` has its own site for a compound
    assignment or an update from a lambda**, for each lambda
    position. `tsc` rejects the form (TS2454), so the site has the
    class of a form that `tsc` rejects. Each other capture of the
    variable with an assignment has the site of a mutable capture.
    The two messages name the cause and do not name the callback
    form.
11. **The S009 message of a binding with an assignment names the
    three forms that are accepted**: the lambda as a direct
    callback of a built-in such as `forEach`, a copy in a `const`,
    and a field of a class.
12. **A program that the checker accepted before this section has
    the same output**, with the exception of rule 16.
13. **The three tiers agree.**
14. **A store through a capture by reference is a store to another
    frame.** A function value that a staying lambda stores in a
    binding that it captures by reference leaves its function: the
    lambda literal owns its environment (§274), as for a store to a
    global. The rule holds for each value that can carry a function
    value on the stack (§118).
15. **The diagnostics of a binding captured by reference do not
    state that `tsc` rejects a form that `tsc` accepts.** A member
    read in the lambda with no fact (rule 8), and a read with no
    value in the state at the lambda (rule 9), have a site with the
    class of a form that `tsc` accepts where `tsc` accepts the
    program. A capture that is S009 gives no second diagnostic for
    the same store.
16. **A local has the null fact after a store of the `null`
    literal** (its initializer or an assignment). The fact follows
    the narrowing flow of §162: it holds at a point if it holds on
    each path to the point, and each other store to the local in
    the flow of the function ends it. A store in a lambda that the
    program calls at once is in the flow of the function. A store
    in each other lambda does not end the fact (problem 8).
17. **A read of a local that has the null fact and a non-null fact
    together is rejected.** At such a point the type of the local
    is `never` for `tsc`, and `tsc` rejects each use that needs a
    type: a member read, a call, an iteration, an index store, and
    a copy that a later member use reads (TS2339, TS2349, TS2488,
    TS2322, measured). The checker does not list the uses: it
    rejects each read. The message states that TypeScript reads the
    local as `null` at that point, that a store in a callback does
    not change that, and that `null as T | null` in the declaration
    is the form. The site has the class of a form that `tsc`
    rejects for the uses that `tsc` rejects, and a class of a form
    that `tsc` accepts for the others (a `return`, an argument, an
    index read, a spread).
18. **`null as T | null` is accepted** for a nullable reference
    type `T | null`. Its type is `T | null`, its value is `null`,
    and it gives no null fact.

### 374.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected with S009 at each lambda.
2. **An accept entry**,
   `corpus/accept/a526-assignment-from-a-staying-lambda.ts`,
   `js-comparable: yes`: a sum, a maximum, a counter with `++`, a
   string; an assignment of a parameter; a class instance and a
   nullable reference; a `let` of an outer block with the lambda in
   a loop; nested staying lambdas; `map`, `filter`, `reduce`,
   `sort`, `find`, `some`, and `flatMap` with a callback that
   counts; `Map.forEach` and `Set.forEach`; a lambda that the
   program calls at once; a `return` after an assignment; a
   callback that throws after an assignment, with the value after
   the `catch`; an async function that awaits after the call; a
   `FixedArray` receiver; the counter of a `for`; a search with
   `let best = null as Box | null;`, a store in the callback, and a
   member read after a test; a function value that a callback
   stores, called after the call. The golden is checked by hand.
3. **Reject entries**, each with its measured `tsc` header:
   - `r574`: a `const` lambda with an assignment, called later
     (S009; `tsc` accepts). The message has the text of rule 11.
   - `r575`: problem 6 (S009; `tsc` TS2454).
   - `r576`: problem 7 (the read before an assignment; `tsc`
     TS2454).
   - `r577`: the first item of problem 5 (S011; `tsc` accepts).
   - `r578`: the first program of problem 8 (the diagnostic of
     rule 17; `tsc` TS2339).
4. **A test of the three tiers for the forms that the corpus does
   not hold**: a generator as the function; a collection in the
   callback and in a `sort` comparator while the frame slot holds
   the only reference; a value type, with a field store and a whole
   store; a method with `this` in the callback; recursion; the programs of problem 10 (a
   captured number, a captured class instance with a collection, a
   lambda that captures only a `const` of the function, and the
   form that the program calls at once). It states its cost and
   builds one C program.
5. Unit tests, each with a control of the same shape that gives the
   other result:
   - rule 1: each position; a lambda in parentheses, a lambda in a
     `const`, an argument of a user function, an argument of a user
     method with the name `forEach`, an async arrow, `then`, and a
     lambda that the function returns are S009;
   - rule 2: the derived set against `Callee::runs_script`;
   - rule 4: a leaving lambda in a staying lambda, and the reverse;
   - rule 6, in the two source orders;
   - rule 8: the six narrowing rows of the measurement (a store of
     null in the callback then a read; a fact before the callback
     and a read in it; a test, a store, and a read in the callback;
     a loop head; a field path) and the accepted row (a test then a
     store in the callback);
   - rule 9: a read in the callback before a store in the function;
     a store then a read in the callback (accepted); a `const`
     assignment; `break` and a `return` of a value in a callback;
   - rule 10: each binding kind, and `k = k + x` for the `for…of`
     variable;
   - rule 10a: the compound assignment in a staying lambda and in a
     `const` lambda;
   - rule 15: each of the three cases, with the class that the
     rejection table gives;
   - rule 16 and rule 17, each compared with `tsc` 5.9.2: the
     programs of problem 8; the same with no callback; a store of a
     non-null value on one path of an `if`; a store in a loop body;
     a call of a function value; a `for…of` over the local; an index
     store; a copy to a `const` then a member read; `return a;`, an
     argument, an index read, and a spread (rejected here, accepted
     by `tsc`, with the class of rule 17); a store in a lambda that
     the program calls at once (accepted);
   - rule 18: the declaration with and without a type annotation,
     an assignment `a = null as A | null`, and a type that is not a
     nullable reference (rejected).
   - A LIR verifier test of rule 14: a hand-built function that
     stores a function value with a stack environment through an
     address is reported, with a control. If the LIR does not carry
     the fact, the round stops and reports it (core principle 8).
6. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it (design invariant 5).
7. **The rejection tables are total** (§154): the changed message
   moves its witness texts, and the example of the mutable capture
   site shows a form that stays rejected.
8. The texts that state the capture rule are correct: the language
   reference, the tutorials, the examples, and the comment of the
   definite assignment flow that names C5. The report lists each
   `collisions.md` row that states the old rule, for the contract
   owner.
9. A test of rule 12: each accept entry of the corpus keeps its
   golden, and the LIR text snapshot moves only for a new entry.
10. Cost: one accept entry with no loop above 8 turns. The report
    states the time of `check` on the largest corpus entry at the
    pin and after.
11. `tools/gate.sh full` passes.

### 374.3 Sections this one amends

- §371 rule 7: a staying lambda is not in the rule.
- §162 and collision C7: the null fact of rules 16 and 17.
- The `as` rule (C24): rule 18.
- §372 rule 1 and §162 rule 4: a binding captured by reference has
  the rule 8 of this section.
- Collision C5: the capture by reference of a staying lambda.

### 374.4 Not in this section

- A lambda in a `const` that the function calls, and each other
  lambda that needs a check of where its value goes.
- An async arrow, and a lambda that leaves (a shared cell).
- A capture by reference of a binding of a counted type. It needs
  the handle flow to read a store to a binding of the function as
  a transfer.
- An assignment of the variable of a `for…of` from a lambda.
- `Map.groupBy`, and a lambda in parentheses or in a cast.
- A store in a lambda that the program calls at once as a definite
  assignment after the call. `tsc` accepts it.
- A field store to a value type binding from a lambda. The lambda
  captures a binding with no whole assignment by value, so the
  store goes to a copy: `w.x += x` in a callback leaves `w.x` as it
  was, in each tier, also for a `const`. Older than this section;
  the next section has it.
- A fact that an argument of a call of a lambda at once makes
  (`((p: i32): void => { a = null; })((a = new A()).x)`).

### 374.5 Phase Review

### 374.6 Open
