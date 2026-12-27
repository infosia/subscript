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
9. **§119 holds.** A JSON helper has no reload slot and no entry
   of the declaration hash. Old code calls the helper of its own
   generation.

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

### 426.4 Not in this section

- The helpers of `decodeURI`, `decodeURIComponent`, and
  `Error.prototype.toString`, and the shared instances that hold
  the position of their first use (`Promise.resolve`, the promise
  reactions, the C callback adapter).
- A helper of a child type that two root types share.
