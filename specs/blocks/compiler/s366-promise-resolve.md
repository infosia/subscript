<!-- §366 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 366. `Promise.resolve`

*(Added 2026-11-30.)* Origin: `specs/tracking/backlog.md` item 18
(§350.6 item 5, §166.3 item 1).

Problem, measured at `44c47199` with `tsc` 5.9.2 and the options of
`tsconfig.json`:

1. **`Promise.resolve(value)` is rejected.** `return
   Promise.resolve(7);` in a function with the result `Promise<i32>`
   gives S013 "Promise static `Promise.resolve(...)` is not in the
   language". `tsc` accepts it.
2. **A function with no `await` that returns a handle is a common
   form**: a result that is ready on one path, and an async call on
   the other path. Without `Promise.resolve` the function must be
   `async`, or the ready path must call an async function that the
   program adds for that purpose.
3. **The language has the meaning already.** A call of `async
   function r(v: T): Promise<T> { return v; }` gives a handle with
   the value `v`.
4. **A Promise static in an `await` operand has a wrong message.**
   `await Promise.resolve(1)`, `await Promise.reject(e)`, `await
   Promise.allSettled(ps)`, and `await Promise.any(ps)` each give
   S016 "unknown name `Promise`". The name is known; the member is
   not in the language.
5. `tsc` accepts each of these: `Promise.resolve(1)`,
   `Promise.resolve()`, `Promise.resolve<string>("s")`,
   `Promise.resolve<Box | null>(null)`, `Promise.resolve(new Box())`,
   an element of the array of `Promise.all`, and
   `Promise.resolve(one())` for a handle `one()`.

### 366.1 Rules

1. **`Promise.resolve(value)` is in the language.** Its result has
   the type `Promise<T>`, where `T` is the type of the argument.
2. **The call has the meaning of a call of `async function r(v: T):
   Promise<T> { return v; }`.** Each rule of an async call applies
   to it: the handle must reach an `await` or a holder (S013), the
   result types that an async function can have, and the point
   where a waiter continues.
3. **The place gives `T`.** If the call has one type argument, it is
   `T`, and the argument is checked in a place of that type. If the
   call is in a place of the type `Promise<U>` (a `return`, an
   annotated declaration, an argument), the argument is checked in
   a place of the type `U`. So `return Promise.resolve(7)` in a
   function with the result `Promise<u8>` gives a `u8`. The
   `return` of an async function with the result `Promise<U>` is
   such a place also: the call has the place that a call of a
   generic async function has there.
4. **`Promise.resolve()` has the type `Promise<void>`.**
5. **An argument that is an async handle is rejected.**
   `Promise.resolve(one())` gives S013 with a message that names the
   form, and an alternative block that shows the handle with no
   `Promise.resolve`. `tsc` accepts the form and gives the type of
   the inner result.
6. **More than one argument, a spread argument, and more than one
   type argument are rejected** with S013. `tsc` rejects each of
   them; the sites have the class `TscRejects`. A type argument
   with no argument (`Promise.resolve<i32>()`) is rejected also:
   `tsc` gives TS2554.
7. **The call is a value in each place that takes a handle**: an
   `await` operand, a `return`, a local, an element of the array of
   `Promise.all` and `Promise.race`, and an argument.
8. **Each other Promise static stays rejected, with one message in
   each position.** `Promise.reject`, `Promise.any`,
   `Promise.allSettled`, and each other member give the S013 of
   `PromiseStaticCall`, also in an `await` operand (problem 4).
   `new Promise` does not change.
9. **The three tiers agree**, and the output is the output of
   `node` for an entry that `node` can run.

### 366.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 is
   rejected with the diagnostics of problems 1 and 4.
2. **An accept entry**, `corpus/accept/a517-promise-resolve.ts`. It
   has: a function with no `async` that returns `Promise.resolve`
   on one path and an async call on the other; `await
   Promise.resolve(1)`; a string, a class instance, and a nullable
   class with a type argument; a `u8` from the place of a `return`;
   `Promise.resolve()` with an `await`; a `Promise.resolve` element
   beside an async call in `Promise.all` and in `Promise.race`; a
   handle in a local that a later `await` reads. It prints one line
   for each. The entry runs under `node`, or its header cites the
   collision that prevents it.
3. **A reject entry**, `corpus/reject/r569-promise-resolve-handle.ts`:
   rule 5. The header states that `tsc` accepts, measured.
4. `r98` keeps its diagnostic. If `r98` is `Promise.resolve`, it
   moves to a static that stays rejected, and the report states it.
5. Unit tests in the same commit: rule 3 for a type argument and for
   each kind of place; rule 4; each form of rule 6; rule 8 for
   `reject`, `any`, `allSettled`, and `withResolvers`, each in an
   `await` operand, a local, an argument, and a `return` (S013, no
   S016), with `Promise.resolve` in the same positions as the
   control; a statement
   `Promise.resolve(1);` with no `await` is the S013 of a dropped
   handle (rule 2).
6. The tests that compare a rejection class with `tsc` record each
   new site. The alternative block of `PromiseStaticCall` shows a
   static that is still rejected.
7. The LIR text snapshot gains the functions of the new entry
   (`codegen/tests/lir`), and no other golden moves.
8. The texts that state the Promise statics are correct: the
   language reference, the tutorials, `collisions.md` rows that the
   report names for the contract owner, and the prelude comment if
   one states the rule.
9. Cost: one accept entry with no loop. The header states the
   measured time of its tiers.
10. `tools/gate.sh full` passes.

### 366.3 Sections this one amends

- §166 rule 12 and §350.4: `Promise.resolve` is not in the list of
  rejected statics.
- §166.3 item 1 closes. §350.6 item 5 closes for `Promise.resolve`.

### 366.4 Not in this section

- `Promise.reject`: the language has no value that an `await`
  throws from a handle with no async function.
- `Promise.any` and `Promise.allSettled`: each needs a result type
  that the language does not have (an aggregate error; a record
  with a status).
- `Promise.withResolvers` and `new Promise` (§166).
- The flattening of a handle argument (rule 5).

### 366.5 Phase Review

Form.

- `check_promise_resolve`
  (`compiler/src/check/expr/promise_resolve.rs`) makes one async
  function for each value type, `[[Promise.resolve]]<T>(v: T): T`,
  and the call is an ordinary async call of HIR. HIR, LIR, and the
  three tiers do not change. `Promise.resolve()` calls the async
  function with an empty body that the checker has for a turn.
- `T` comes from the type argument, then from a place `Promise<U>`,
  then from the type of the argument.
- An `await` operand of the form `Promise.<member>(…)` goes to the
  path of each other call. One path decides each Promise static in
  each position.
- The return path of an async function reads `Promise.resolve` as a
  call that gives a handle (`compiler/src/check/async_return.rs`),
  as it reads a generic async call.

Measured.

| Item | Result |
|---|---|
| `a517` at the contract pin | 5 diagnostics S013 and 5 diagnostics S016 |
| The cause of the S016 | The `await` path sent only `all` and `race` to the call path; each other member was a method call on a value `Promise` |
| `a517` | Equal output in the interpreter, the development tier, the ship tier, and `node` v24.22.1 |
| A golden line of `a517` changed by hand | The `node` comparison fails |
| `tsc` on `Promise.resolve(1, 2)`, a spread, two type arguments, `Promise.resolve<i32>()` | TS2554, TS2556, TS2558, TS2554 |
| `r569` and `r98` under `tsc` | Accepted |
| The LIR text snapshot | 479 lines more, the block of `a517`; 0 lines less |
| The review probes of values, of a collection between the call and the `await`, and of the order of interleaved tasks | Equal in the two native tiers and `node` |
| `async function af(): Promise<u8> { return Promise.resolve(7); }`, and the arrow form | Accepted after the fix round; the development tier prints the values |
| An async `return` of `Promise.all` and of `Promise.race` | Accepted; correct output |

The rounds found these errors of the first contract text. The tests
of rule 8 name the four statics that stay rejected. A type argument
with no argument is rejected (rule 6). The `return` of an async
function is a place of rule 3.

Phase Review (a subagent with no context): no CRITICAL, no MAJOR, 6
MINOR. Four are fixed: the `return` of an async function, two
diagnostics for `Promise.resolve<void>()`, the tests of rule 8 that
did not count the diagnostics, and the tutorial list. Two are in
§366.6.

`tools/gate.sh full` on the tree before this record. The golden that
moved is the LIR text snapshot (acceptance 7):

```text
gate full 56d7ba3f7986bf7f45b67a31f91e6bbeffecb56b dirty:27 debug 4320/0/10 release 4297/0/10 skips 2/0 clippy 4/10/13 goldens-moved 1 exit 0
```

`tools/hygiene.sh`: exit 0.

### 366.6 Open

1. *(Closed by §393, 2026-12-03.)* *(realistic)* In the development tier, an edit that adds the
   first `Promise.resolve` of a value type refuses the hot-reload
   swap: the function of that type is in the declaration hash, as
   the helper of `then` is (§186 rule 8). Read from the code, not
   measured.
2. *(contrived)* `await Promise.resolve;` with no call gives S016
   "unknown name `Promise`".
3. `Promise.resolve(null)` with no place is S100 (no candidate for
   `T`). `tsc` accepts it.
4. `Promise.resolve(f())` for `f(): void` is the S100 of a `void`
   expression. `tsc` accepts it.
5. The items of §366.4.
