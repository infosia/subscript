<!-- §393 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 393. A swap adds a new instance that the compiler makes

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` items 17 and
43 (§119.5, §366.6 item 1); the owner selected the form on
2026-12-03.

Problem, read at `d2ba7d82`.

1. **A swap is accepted only if the declaration hash is unchanged**
   (`codegen/src/reload.rs`, §8.2). Each function in the module
   enters the hash, except a synthesized helper (§119).
2. **A generic function or method has one function for each list of
   type arguments that the program uses** (an instance). Each
   instance enters the hash.
3. **So a body edit that makes the first use of a new instance
   refuses the swap**: `f<f32>(x)` in a body, where only `f<i32>` was
   used before. The edit changes no declaration that the user wrote.
   An edit that adds the first `Promise.resolve` of a value type
   refuses the swap in the same way (§366.6 item 1).
4. **The slot of a function is its position in the module**, and a
   swap requires the same count of slots. A new function moves the
   position of each later one.
5. **Design invariant 3 makes the development tier the iteration
   form**. A refused swap restarts the program and loses its state.

### 393.1 Rules

1. **An instance does not enter the declaration hash.** An instance
   is a function that the compiler makes from a generic declaration
   for one list of type arguments, and a function that the compiler
   makes for a value type, such as the function of `Promise.resolve`
   (§366). HIR has the instances only, not the generic declaration
   (`compiler/src/hir.rs`), so the hash cannot hold the declaration.
1a. **The session holds the signature of each instance key that it
    has.** At a swap, each instance of the new generation whose key
    the session has must have the same signature text (the text that
    the hash uses for a function). If one differs, the swap is
    refused with the label of that instance. A new key is not a
    change. An edit of the signature of a generic declaration changes
    the signature of each instance in use, so the swap is refused.
    The escape facts of the lambda parameters in the body of an
    instance (§118) are part of the signature of the instance, not of
    the hash.
2. **Each function with a slot has a key**: its symbol for a
   function that the user declared; the generic declaration and the
   type arguments for an instance.
2a. **LIR carries the key of each function.** The symbol of a HIR
    function holds its identity and the instance key
    (`compiler/src/check/identity.rs`). The LIR input of a function
    (`codegen/src/lir.rs`, `FunctionInput`) and the LIR function
    (`compiler/src/lir.rs`) keep it, so the reservation of slots
    reads the key. A name is not a key: two modules can declare one
    name. The LIR text does not print the key.
3. **A swap keeps the slot of each key that the session has**, and
   gives each new key a new slot after the last slot. The table of
   the session grows. No slot changes its number.
4. **A key that the new generation does not have keeps its slot and
   its last code.** No call of the new generation reaches it. A
   function value taken before the swap keeps that code, as a value
   of a retained module does (§8.2 "Retained code").
5. **A key that comes back in a later generation gets its slot
   again.**
6. **A new instance of a generic class still refuses the swap** if
   it adds a class to the module. The round measures it and reports
   the reason; a later section can change it.
7. **The ship tier does not change.**

### 393.2 Acceptance

1. **Red first.** At the contract pin the tests of items 2 and 3 get
   a refused swap.
2. A reload test: a session runs `f<i32>`; an edit adds a call of
   `f<f32>` in a body; the swap is accepted; the output is that of a
   fresh run of the edited program. Control: an edit that changes
   the signature of `f` is refused, with the label of the instance
   `f<i32>`.
3. The same for the first `Promise.resolve` of a value type in an
   async body.
4. Rule 4 and rule 5: an edit removes the only use of `f<f32>`, a
   later edit adds it again; each swap is accepted and the second
   uses the slot of the first.
5. Rule 3: a generic function is not a value in the subset
   (`InstantiationExpression`, `GenericFunctionValue`). A function
   value of a plain function `g` that calls `f<i32>`, stored in a
   global before a swap that changes the body of `f` and adds
   `f<f32>`, runs the new body of `f<i32>` after the swap: the call
   in `g` goes through the slot of the key of `f<i32>`.
6. Rule 6: a test that pins the result for a new instance of a
   generic class, with the reason in its comment.
7. Each other test and each golden is unchanged, except:
   - `first_generic_function_instance_refuses_a_body_swap`
     (`codegen/tests/reload.rs`) pins the refusal that this section
     removes; it changes to an accepted swap.
   - `void_catch_helper_keys_enter_the_declaration_hash`
     (`codegen/tests/promise_reaction.rs`) pins §186 rule 8 and §292
     rule 3: the catch helper keys and their order enter the hash. If
     a live Context holds a number that the order of those keys
     gives (a pending reaction, a table index), the keys stay in the
     hash: they are not instances of rule 1, and the test stays. If
     not, they follow rule 1, and the test changes. The round reads
     the code, states which, and gives the evidence.
8. `tools/gate.sh full` passes.

### 393.3 Sections this one amends

- §8.2 (the hash and the slots), §119.5 item 2 and §366.6 item 1
  close.

### 393.4 Phase Review

Form.

- An instance is a HIR function whose symbol starts with
  `hir::INSTANCE_IDENTITY_PREFIX` (`compiler/src/check/identity.rs`);
  the compiler and the session read the one constant. The
  instances of `Promise.resolve`, `then`, and `catch` helpers have
  such a symbol.
- The LIR function keeps the HIR symbol (`compiler/src/lir.rs`,
  `codegen/src/lir.rs`, `codegen/src/lir/builder.rs`). The LIR text
  does not print it.
- The slot reservation of a reload (`codegen/src/lower/host_entries.rs`)
  takes the map from key to slot of the session. A key is the kind
  of the function and its symbol text (a constructor and a method
  also the class id); the initializer has a fixed key. A lambda, a
  default function, and a §119 helper have no slot.
- The session (`codegen/src/reload/instances.rs`) holds the
  signature text of each instance key, with the escape facts of the
  lambda parameters of its body, and checks them in the order of the
  keys. A refusal names the instance (`f<i32>`, `C.m<i32>`). The
  check of a fixed slot count is removed; the table grows.

Measured.

| Item | Result |
|---|---|
| Red at the contract pin: a new `f<f32>`, a new `Promise.resolve<i32>` | `DeclarationChanged` each |
| Tests of acceptance items 2 to 6 (`codegen/src/reload/instance_tests.rs`), and a swap that adds a `catch` key (`codegen/tests/promise_reaction.rs`) | Pass |
| A new instance of a generic class | Refused: it adds a class (rule 6) |
| The review: 16 sequences of swaps against a fresh session of each source | Equal output at each step; a suspended async or generator frame gets `stale coroutine after reload` |
| The LIR text snapshot, the ship tier | Unchanged |

The rounds ran on codex. The coding agent stopped three times on a
missing fact of the form (HIR has no generic declaration; LIR has no
symbol; a generic function is not a value), and the contract got
rules 1a and 2a and a new acceptance item 5. A fourth stop named two
tests that pinned the removed refusal (acceptance item 7). The `catch`
helper keys follow rule 1: no live record holds a number from their
order; a pending frame holds a code address of its retained module
(`runtime/src/context/async_scheduler.rs`).

Phase Review (a subagent with no context): no CRITICAL, no MAJOR, 7
MINOR. Fixed: a test file of 2,001 lines; the lambda escape facts of
an instance body in the hash (rule 1a now); a refusal label that
followed `HashMap` order and had no class; three stale documentation
texts; an unapproved verb; a repeated spelling of the instance prefix.
Open: item 1 of §393.5. The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full 09957f906acb7935a108aec47977ac8cc5bffda0 dirty:27 debug 4540/0/10 release 4517/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 393.5 Open

1. A signature edit of a generic declaration while no instance of it
   is in use is accepted. A later edit that uses the instance again
   is refused, and only a restart clears it: the session keeps the
   old signature (rule 1a). The message names the instance.
2. A new instance of a generic class refuses the swap (rule 6).
