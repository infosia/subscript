<!-- §426 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 426. A JSON helper takes the position of its call

*(Added 2026-12-27.)* Origin: backlog item 73, the measurement
rounds of `specs/tracking/m73-json-check-cost.md`, and the owner
decision of 2026-12-27: the helpers of one type and direction are
shared, the position of the call is a parameter, the text of the
target type of a `parse` is a part of the key, and the helpers of
a child type belong to one root type.

Problem, measured at `10bad6b2` (release CLI, arm64):

1. **Each `JSON.stringify` and `JSON.parse` call makes its own
   helper functions.** A chain of 10 classes with 100 `JSON.parse`
   calls makes 2,500 helper functions. 400 calls take 1.00 s to
   check. The emitted C of `a70` has 362,831 bytes.
2. **Cause.** Each expression of a helper holds the position of
   the one call that made it (`compiler/src/check/json.rs`), so
   that a trap, a `throw`, and an allocation inside the helper
   report the line of the call. The position is a constant of the
   HIR and of the LIR. Two calls of one type differ in that
   position only, and a `parse` in the text of its target type.
3. **A prototype with the position as a parameter** (the checker
   and the ship tier) makes 25 helpers for the 2,500, checks the
   400 calls in 0.019 s, and emits 203,730 bytes for `a70`.

### 426.1 Rules

1. **A function has a position source.** The HIR and the LIR
   carry one fact on each function: its positions are its own, or
   its positions are the position of its call. The second kind is
   a *caller-position* function. Only a synthesized helper (§119)
   is a caller-position function.
2. **Each position of a caller-position function is the reserved
   position.** Each expression, statement, parameter, and trap
   site of its body carries one reserved `Pos` that names no
   source place. No stage reports the reserved position, and no
   stage gives it an entry of a position table: a stage that
   meets it where it needs a position of the source stops with an
   internal error. So a consumer that does not know the fact
   fails at the build, for each module with a JSON call.
3. **A call gives the position.** A call of a caller-position
   function from a function with its own positions gives the
   position of the call instruction. A call from a
   caller-position function gives the position that it received.
   The LIR states this on the call; no tier derives it from a
   name or a type.
4. **Each tier reads the position through one function.** In a
   caller-position function, each place that needs a position at
   run time (a trap, a guard, a runtime call with a position, a
   `throw`, an allocation, a lifetime check of the development
   tier) reads the received position.
   - The C emitter and the JIT lowering: the function has one
     more parameter after its declared parameters, a position
     identifier of 32 bits, and a caller passes it. One function
     of each tier gives the position operand of an instruction,
     and no other code of that tier turns a `Pos` of an
     instruction into an identifier.
   - The interpreter: a frame of a caller-position function holds
     the received `Pos`, and one function gives the position of a
     fault.
5. **The LIR verifier knows the kind.** A caller-position
   function is a synthesized helper, is not async, is not a
   generator, makes no lambda, and is not a function value. A
   call of one carries the position fact of rule 3. A function
   with its own positions holds no reserved position.
6. **The JSON helpers are caller-position functions, and one set
   serves each call of its key.** The key of a `JSON.stringify`
   set is the root type. The key of a `JSON.parse` set is the
   root type and the text of the target type as the call spells
   it. A set is the root helper and the helpers of each type that
   the root type reaches. Two root types do not share a helper of
   a child type.
7. **A rollback of the checker removes a set that it made.** A
   stage that removes synthesized helpers (a failed loop
   assumption, the restore of an opaque snapshot) removes the
   entry of the key with them, as it does for the shared
   instances of §328.
8. **No output changes.** Each trap, each uncaught exception, and
   each allocation of a helper reports the position of the call
   that reached it, as before: the kind, the message, the file,
   the line, and the column. Each program prints what it printed.
   The checker accepts and rejects the same programs, and each
   diagnostic keeps its code, its text, and its position. The
   order of the diagnostics of rule 10 among the other
   diagnostics of a rejected program, and their count at one
   position, are not a part of this rule (§426.5 items 1 to 3).
9. **§119 holds.** A JSON helper has no reload slot and no entry
   of the declaration hash. Old code calls the helper of its own
   generation.

10. **A whole-module pass reports a fault of a helper at each
    call that reaches it.** A pass that walks the finished module
    (the `undefined` spelling pass, the layout pass) keeps its
    time, its gate, and its rule. If its rule fires on a node of
    a caller-position function, it reports the diagnostic at the
    position of each call, in a function with its own positions,
    that reaches that function. One function gives those calls
    from the finished module, and a module with no such fault
    does not build the table. No code of the JSON check states
    the rule of such a pass a second time, and no stage reports
    a fault of a helper at the time the helper is made.
11. **A diagnostic never shows the reserved position.** The place
    where a diagnostic enters the list of the checker, and the
    renderer, keep the code and the message of a diagnostic at
    the reserved position, print no location, and add one note.
    No program written in good faith reaches this path after
    rule 10; it is the total check of rule 2 for the checker.
12. **A call site reads no position of a caller-position
    callee.** Where the lowering gives an instruction of the
    calling function a position of the callee (a parameter, a
    constructor), one function returns the position of the call
    if the callee item holds the reserved position.

### 426.2 Amendments

- §119, the problem statement: the checker makes one helper set
  for each key of §426 rule 6 for `JSON.stringify` and
  `JSON.parse`. The helpers of `decodeURI`, `decodeURIComponent`,
  and `Error.prototype.toString` stay one for each call.
- §20 and §18: a position of a caller-position function is the
  position of rule 3. The rules of the trap record do not change.

### 426.3 Acceptance

1. With the helpers still one for each call, and each JSON helper
   a caller-position function: no golden moves and no trap
   position moves in the three tiers, except the LIR snapshot.
   This is the Red and Green of rules 1 to 5: a tier that reads
   the position of an instruction fails rule 2.
2. A test builds a caller-position function whose instruction
   reaches the position table of each of the two native tiers and
   the fault position of the interpreter by the path for a
   function with its own positions: each stops with the internal
   error of rule 2.
3. The verifier rejects each violating form of rule 5: an async
   one, one with a lambda, a call with no position fact, and a
   reserved position in a function with its own positions.
4. Counts: the chain of 10 classes has the same count of JSON
   helper functions with 1 call and with 100 calls, for
   `JSON.parse` and for `JSON.stringify`. Two `parse` calls of one type with two spellings of
   the type make two sets, and each message names its spelling.
5. Trap entries, three tiers, each with a first call that
   succeeds and a later call of the same type on a later line
   that fails: `JSON.stringify` of a non-finite number; a cycle;
   a fault inside the helper of a child type; an uncaught
   mismatch of `JSON.parse`. Each reports the line of the later
   call. The pin passes each entry, because it makes a helper
   for each call. The Red is against the shared form with no
   position parameter: a build whose helper body holds the
   position of the first call reports the line of the first
   call for each entry. That build is temporary, and its outputs
   are recorded.
6. An accept entry: calls of one type from a function, a method,
   a lambda, an async function, and a generator, a caught
   mismatch, and a `parse` inside a loop whose assumption fails
   one time (rule 7).
7. Measured and recorded: the check times of the tracking note;
   the bytes of the emitted C of `a70`, `a264`, and `a372`; the
   run time of 1,000,000 `JSON.stringify` calls and 200,000
   `JSON.parse` calls of a class with three scalar fields in the
   two native tiers, against the pin.
8. The reload tests of §119 pass.
9. `tools/gate.sh full`: exit 0.

10. Tests compare the diagnostics of these programs with
    literals: an operand of type `P | undefined` at two calls
    (two S012 at two lines); the same in a generic function with
    no instance (accepted); with a host entry S012; with an
    unrelated error; in a class method beside faults of the
    class (the order of the four S012); a `JSON.parse` whose
    result is a `T | undefined` function result (accepted and
    run); `JSON.stringify(this)` in a method of a value class
    (accepted and run); two `JSON.parse` calls of an array type
    past the plain-frame limit (two S100 at the two calls).

### 426.4 Not in this section

- The helpers of `decodeURI`, `decodeURIComponent`, and
  `Error.prototype.toString`, and the shared instances that hold
  the position of their first use (`Promise.resolve`, the promise
  reactions, the C callback adapter).
- A helper of a child type that two root types share.

### 426.5 Open

Each item is a difference from the pin `0c9b07e6` in a program
that the pin and this section both reject. Measured with the
release CLI. No item changes a verdict, hides the only error, or
prints the reserved position.

1. The table of rule 10 gives the calls in the order of the walk
   of the finished module (functions, then for each class its
   fields, its constructor, and its methods, then globals, then
   the top level). The pin had the order in which the checker
   checked the calls. In a class with a field initializer, a
   method, and a constructor that each hold a rejected
   `JSON.stringify(find(true))`, the pin reports the three in
   the order field, method, constructor, and this section in the
   order field, constructor, method. The same for the update of
   a `for` against its body, and for a static field against a
   method. The finished HIR does not carry the order of the
   check. A form that closes it: the two functions that make a
   helper set record the root and the position of each call, in
   a list that the two rollbacks truncate with the function
   list. It costs one record for each JSON call of a module with
   no fault.
2. The layout pass reports one S100 for one call position. The
   pin reports one for each generic instance: a generic function
   with a `JSON.parse<FixedArray<f64, 200000000>>` call and two
   instances gives the same S100 two times at the pin, and one
   time here.
3. If another error replaces the expression that holds a JSON
   call (a rejected optional chain, `??`, `as`, string `<`, or an
   untyped lambda around it), the finished module holds no call
   that reaches the helper set, and the layout pass reports no
   S100 for it. The S100 comes back after the other error is
   fixed. The `undefined` spelling pass cannot lose a report
   this way: it runs only with no other diagnostic. Contrived:
   it needs an aggregate near 1 GB.
4. The verifier of rule 5 and the pass that sets the call fact
   both derive the fact from the position source of the two
   functions, so that half of the check cannot fail on the
   output of the lowering (core principle 9). The half that
   compares the reserved position with the position source
   compares two separate facts, and rule 2 fails a tier that
   reads a position as a constant.
5. The emitted C of a program with an async function differs
   from the pin in one way: four runtime calls of a suspend
   site (`subscript_rt_async_park`, `subscript_rt_async_await`,
   `subscript_rt_async_await_owned`, and one guard) write the
   position literal with the suffix `u`, as each other position
   operand. 152 of 548 emitted corpus programs differ, each only
   in that suffix. The parameter type is `uint32_t`.
6. Not run at any round: the reload path at run time with a JSON
   helper of two generations (the reload tests of §119 pass),
   the allocation observer with a position of a helper, and a
   worker with a JSON call.
7. `codegen/src/interpreter.rs` has 1,918 lines and
   `codegen/src/lower/func/boundary.rs` 1,906 (§5.y: at most
   2,000).

### 426.6 Phase Review

Seven rounds of the coding agent before the first review (A1,
A2, A3a, A3b, A3c, B, C), and four reviews, each by a reviewer
with no context, each against the pin CLI.

| Review | Tree | CRITICAL | MAJOR | MINOR | Fixed in |
|---|---|---:|---:|---:|---|
| 1 | round C | 0 | 1 | 5 | round D |
| 2 | round D | 0 | 2 | 5 | round E |
| 3 | round E | 0 | 3 | 3 | round F |
| 4 | round F | 0 | 0 | 5 | round G (2), §426.5 (3) |

- Review 1, MAJOR: the `undefined` spelling pass reported at the
  reserved position, and the errors of later calls were lost.
- Review 2, MAJOR: a check written at the call in round D
  rejected `JSON.parse` in a `T | undefined` result; and the
  lowering gave a coercion in the caller the position of a
  parameter of the helper, so `JSON.stringify(this)` in a value
  class stopped with an internal error (a defect of rounds A to
  C, closed by rule 12).
- Review 3, MAJOR: the report at the time a set is made, of
  round E, rejected a generic body with no instance, hid a host
  entry error, and changed the diagnostics of programs with no
  JSON call.
- The three rounds D to F each moved the report of a
  whole-module pass to another time or another rule. Rule 10
  keeps the pass and gives it the one fact it lacked. Review 4
  ran about 18,000 generated programs and 642 corpus files
  against the pin: no changed verdict, no hidden error, no run
  time difference.
- No run time difference was found after review 2 (review 3: 325
  programs).

Gate: `gate full a8dae7a4… dirty:118 debug 4746/0/10 release
4723/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0` on the
tree of round F (the moved golden is the LIR snapshot). Round G
changed the order of one checker walk and removed two leftovers:
`gate quick a8dae7a4… dirty:118 debug 4747/0/10 skips 2
goldens-moved 1 exit 0`. No reviewer read round G. The Linux and
Windows gates did not run.

Red of the trap entries (acceptance 5), development tier, with a
temporary build whose helper body holds the position of the
first call: `t127` reports 10:9 (expected 13:9), `t128` 9:9
(12:9), `t129` 11:9 (17:9), `t130` 9:13 (13:13).

Measured at the landed tree against the pin `0c9b07e6`: part
M73c of `specs/tracking/m73-json-check-cost.md`.
