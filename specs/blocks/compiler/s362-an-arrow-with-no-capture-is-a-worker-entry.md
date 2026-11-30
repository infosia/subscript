<!-- §362 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 362. An arrow with no capture is a worker entry, and a scalar argument of a Promise aggregate has the class of `tsc`

*(Added 2026-11-30.)* Origin: `specs/tracking/backlog.md` items 14
and 33 (§339.5 item 2, §350.6 item 3).

Problem, measured at `9c169e90` with `tsc` 5.9.2 and the options of
`tsconfig.json`:

1. **An arrow with no capture is rejected as a worker entry.**
   `Worker.spawn((i: Inbox<M>, o: Outbox<M>): void => {})` gives
   ``error[S100]: `Worker.spawn` entry must be a directly named
   module-level function; lambdas and other values are not worker
   entries``. `tsc` accepts the call.
2. **The reason of §40.1 does not apply to that arrow.** A worker
   starts in a Context of its own, so its entry cannot read a local
   of the function that spawns it. An arrow with no capture reads no
   such local.
3. **The checker makes an entry from an arrow today.** For a named
   entry with trailing default parameters it builds an arrow of the
   place type and registers that arrow as the worker function
   (§339 rule 6, `compiler/src/check/expr/namespace.rs`).
4. **A scalar argument of `Promise.race` or `Promise.all` shows a
   block that states "TypeScript accepts".** `Promise.race(x)` with
   `x: i32` gives S013 with that block. `tsc` rejects the call with
   TS2769. `Promise.all(x)` gives the same block and the same TS2769.
5. **`tsc` accepts an argument that it can iterate.**
   `Promise.race(xs)` with `xs: i32[]`, and `Promise.race(s)` with
   `s: string`, have no `tsc` diagnostic. For those the block is
   correct.

### 362.1 Rules

1. **An arrow with no capture is a worker entry.** The argument of
   `Worker.spawn` is the name of a module-level function (§40.1,
   §339 rule 6) or an arrow. Parentheses around the argument do not
   change the rule.
2. **The message types of an arrow entry come from the call.** If
   the call has the two type arguments, they are `In` and `Out`. If
   it has none, the first parameter must have the annotation
   `Inbox<In>` and the second parameter the annotation `Outbox<Out>`.
3. **The arrow is checked against the place type**
   `(inbox: Inbox<In>, outbox: Outbox<Out>) => void`. A parameter
   with no annotation takes the type of the place. The function
   place rule of §339 rule 6 applies: the arrow can have fewer
   parameters, and a value result is discarded.
4. **A call with no type argument and a parameter with no
   annotation is rejected.** The diagnostic is the S100 of the entry
   shape (`WorkerEntryShape`). Its alternative block shows the call
   with two type arguments.
5. **An arrow that captures is rejected.** A capture is a local or a
   parameter of an enclosing function, or `this`. The diagnostic is
   S100. Its message names the first capture in source order:
   ``"`Worker.spawn` entry captures `<name>`; a worker runs in a
   Context of its own and cannot read a local of the function that
   spawns it"``. A read of a module-level name is not a capture.
6. **An async arrow is rejected** with the S100 of an async entry
   (`WorkerEntryAsync`).
7. **An arrow entry in a generic body is rejected.** If a type
   parameter is in scope at the call, the diagnostic is S100 and its
   message states that a worker entry in a generic function has no
   instance of its own.
8. **A type annotation that does not agree with the type arguments
   keeps its diagnostic.** `Worker.spawn<A, A>((i: Inbox<B>) => {})`
   gives the S100 of `WorkerExplicitMessageIdentity`.
9. **Each other argument stays rejected.** A local that holds a
   function value keeps `WorkerEntryLocalValue`. A member read, a
   call result, and each other expression keep
   `WorkerEntryNotNamedFunction`, and so does a function
   expression. Its message becomes
   ``"`Worker.spawn` entry must be a module-level function or an
   arrow with no capture"``.
10. **Each arrow is one worker function.** The checker registers the
    arrow as a synthesized function, as it does for the arrow of
    problem 3. Two calls at two sites have two functions.
11. **The message rules do not change.** The classes `In` and `Out`
    of an arrow entry are transferable (§40.1), and the affinity
    rules of §40.1 apply to the result.
12. **The tiers agree.** The development tier and the ship tier give
    the same output. The interpreter does not run a worker (§40).
13. **The input diagnostic of a Promise aggregate has two sites.**
    One function of the checker gives the iteration kind of a type,
    and `for…of` reads the same function. If the type has
    elements, or is a bare `Map`, the site is `PromiseRaceInput` or
    `PromiseAllInput`, as today. `tsc` iterates each of those
    (measured: an array, a `string`, a `Map`, a `Set`, a
    generator). For each other type the site is
    `PromiseRaceNotIterable` or `PromiseAllNotIterable`, with the
    class `TscRejects`. The new site renders no block.
14. **The message of the new site names the form.** The text is
    ``"Promise.race requires Promise<T>[]; `<type>` is not an
    array"``, and the same with `Promise.all`.

### 362.2 Acceptance

1. **Red first.** A CLI built at the contract pin rejects the accept
   entry of item 2 with the diagnostic of problem 1. At the pin,
   the program of problem 4 renders the block.
2. **An accept entry**, `corpus/accept/a514-worker-arrow-entry.ts`.
   It has these entries, and prints one line for each:
   - an arrow with two annotated parameters and a `void` result;
   - an arrow with two type arguments at the call and no annotation;
   - an arrow with two type arguments and one parameter;
   - an arrow with an expression body that has a value;
   - an arrow that reads a module-level `const` and calls a
     module-level function;
   - an arrow in a method of a class, with no read of `this`.
   Each worker gets one message and posts one message back. The
   arrow with one parameter has no outbox, so it gets one message
   only. The header is `interpreter: no` and `js-comparable: no` with the
   reasons of `a490`.
3. **`r106` stays.** Its diagnostic has the message of rule 5 with
   the name `increment`, at the read of `increment`.
4. **A reject entry**,
   `corpus/reject/r567-worker-arrow-entry-no-message-types.ts`: the
   form of rule 4 with a declared destination,
   `const w: Worker<M, M> = Worker.spawn((i, o) => {})`. The header
   states that `tsc` accepts, measured.
5. **A reject entry**,
   `corpus/reject/r568-promise-race-scalar.ts`: `Promise.race(x)`
   with `x: i32`. The header states `tsc: rejects` with TS2769,
   measured. The diagnostic has no "TypeScript accepts" block.
6. Unit tests in the same commit, one for each: an arrow that reads
   `this` (rule 5); an arrow that captures a parameter (rule 5); an
   async arrow (rule 6); an arrow entry in a generic function and in
   a method of a generic class (rule 7); the form of rule 8; a local
   that holds an arrow (rule 9); a member read (rule 9).
7. Unit tests for rules 13 and 14: `Promise.all(x)` and
   `Promise.race(x)` with `x: i32`, with a `boolean`, and with a
   class instance have the new site and no block. The same calls
   with `xs: i32[]` and with `s: string` keep the site with the
   block.
8. The tests that compare a rejection class with `tsc` record each
   new site and each changed message (the rejection targets, the
   witness index, the examples). The alternative block of
   `WorkerEntryNotNamedFunction` shows a form that the checker
   rejects after this section and that `tsc` accepts.
9. The texts that state the entry rule are correct: §40.1 (item 1
   of §362.3), the prelude comment if it has one, and the generated
   API text and language reference.
10. `r107`, `r109`–`r111`, and each worker accept entry give the
    same output at the pin and after.
11. Cost: one accept entry with six workers. Each worker handles one
    message. The entry has no loop above 8 turns. The header states
    the measured time of the two tiers.
12. `tools/gate.sh full` passes.

### 362.3 Sections this one amends

- §40.1, the first item: an entry is a directly named module-level
  function or an arrow with no capture.
- §339.5 item 2 closes.
- §350.6 item 3 closes.

### 362.4 Not in this section

- Message types from the declared type of the destination
  (`const w: Worker<M, M> = Worker.spawn((i, o) => {})`). `tsc`
  infers them. The call takes type arguments (rule 4).
- A local `const` that holds an arrow with no capture as the
  argument. `tsc` accepts it.
- An arrow entry in a generic body (rule 7).
- A union of types that `tsc` iterates (`i32[] | Set<i32>`) as the
  argument of a Promise aggregate. It is not an iteration subject
  of the checker, so it has the site of rule 13 with no block. The
  `tsc` result is not measured.
- An arrow entry with more than two parameters. It gives the S100
  of `WorkerEntryParameterCount`, also where each later parameter
  has a default. A named entry accepts that form (§339 rule 6).

### 362.5 Phase Review

Form.

- An arrow argument of `Worker.spawn` goes to `check_worker_arrow`
  (`compiler/src/check/expr/worker_arrow.rs`). The checker checks it
  against the place type and registers it as a synthesized function
  with the symbol `[[worker-arrow#N]]`.
- A lookup that crosses the frame of the entry arrow is a capture
  (`compiler/src/check/lookup.rs`). The entry site reports the first
  one, and the general capture diagnostics do not fire for it.
- `iteration_subject` (`compiler/src/check/stmt.rs`) gives the
  iteration kind of a type. `for…of` and the input check of a
  Promise aggregate read it.
- The named path and the arrow path give one shape message from one
  constant.

Measured.

| Item | Result |
|---|---|
| `a514` at the contract pin | 6 diagnostics, each the S100 of problem 1 |
| `a514` after | `11`, `22`, `one`, `44`, `150`, `66` in the development tier and the ship tier; 0.20 s for the two tiers in a debug build, 1 C build |
| An arrow inside the entry that reads a `let` of the function that spawns | S100 with the name, at the read |
| An arrow inside the entry that reads a local of the entry | Accepted; correct output |
| `Promise.race(x)` with `x: i32`, before | S013 with the "TypeScript accepts" block |
| The same, after | S013 with the text of rule 14 and no block |
| `tsc` 5.9.2 on the argument of an aggregate | TS2769 for `i32`, `boolean`, a class instance, an enum, a function, `Promise<i32>`, and `i32[] \| null`; no diagnostic for an array, a `string`, a `Set`, a `Map`, a generator, and a `FixedArray` |
| `r567`, and the "accepts" form of each changed block, under `tsc` | Accepted |
| `r568` under `tsc` | TS2769 |

The implementation rounds found four errors of the first contract
text. A function expression has the site of rule 9, not a site of
its own. An arrow with one parameter has no outbox, so it posts no
message. `for…of` rejects a bare `Map` and `tsc` iterates it, so
rule 13 names the iteration kind and not the `for…of` result. An
arrow with more than two parameters is rejected (§362.4).

Phase Review (a subagent with no context): no CRITICAL, no MAJOR, 4
MINOR. Three are fixed: the tutorial text, the purpose line of
`r106`, and three messages that stated a named function as the only
entry form. The fourth is §362.6 item 1.

`tools/gate.sh full` on the tree before this record:

```text
gate full 3eb29cd3f6d370914c1d0b868d8c760309231aea dirty:36 debug 4278/0/10 release 4256/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 362.6 Open

1. *(realistic)* The block of `r567` shows a named entry with one
   parameter. A site has one block, and the site of the entry shape
   has that one. Rule 4 holds: the alternative has the two type
   arguments.
2. The items of §362.4.
