<!-- §396 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 396. A getter call through a constraint

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 61
(§381.4) and the backlog review at `b718da2f` (rank 3).

Problem, measured at `6e041836` with `tsc` 5.9.2. The prelude is
`interface I { get g(): (n: i32) => i32; }` and a class
`K implements I` whose getter returns `(n: i32): i32 => n + 1`.

| Form | This checker | `tsc` |
|---|---|---|
| `function q<T extends I>(t: T): i32 { return t.g(4); }` | S018 "`I` has no method `g`" | accepts |
| `const f = t.g; return f(4);` in the same body | accepts; prints 5 | accepts |
| `return t.g(true);` | S100 (argument type) | TS2345 |
| `interface I { g(n: i32): i32; }` and `t.g(4)` | accepts; prints 9 | accepts |
| `interface I { g: (n: i32) => i32; }` or `readonly g` | S100: a member form outside the subset | accepts |

1. **§381 makes `o.g(…)` a call of the value that the getter
   returns**, for a receiver of a class type.
2. **The check of a body with a type parameter** finds a method of
   the constraint, and skips the getters of the constraint
   (`compiler/src/check/interface.rs`). The call through a
   constraint in an instance (`compiler/src/check/constraint_call.rs`)
   also declines a getter.
3. **The read of the getter through the constraint works**, so the
   call with a local between is accepted.

### 396.1 Rules

1. **A call `t.g(…)`, where `t` has a type parameter whose constraint
   has an instance getter `g` of a function type, is a call of the
   value that the getter returns** (§381 rule 1). The receiver is
   evaluated one time; the getter runs one time, before the
   arguments.
2. **The value has the rules of an indirect call** (§381 rule 2),
   with the function type of the getter in the constraint: in the
   body with the type parameter, and in each instance.
3. **A getter of a type that is not a function type is rejected**
   (§381 rule 3).
4. **An interface member that is a field of a function type stays
   outside the subset**; this section does not change it.
5. **The three tiers agree.**

### 396.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 gets
   S018.
2. **An accept entry**, `corpus/accept/a542-a-getter-call-through-a-constraint.ts`,
   `js-comparable: yes`: a call through a constraint with two classes
   that implement it; a getter with a side effect that counts its
   runs (the count is one for each call); an argument with a side
   effect after the getter (the order is that of `node`); an async
   function type whose handle the caller awaits; the golden checked
   by hand and against `node`.
3. **A reject entry** with its measured `tsc` header: a wrong
   argument type (TS2345), and a getter of a type that is not a
   function type.
4. Unit tests, each with a control of the same shape.
5. Each other accept entry keeps its golden.
6. `tools/gate.sh full` passes.

### 396.3 Sections this one amends

- §381.4: the call through a constraint.

### 396.4 Phase Review

Form.

- The check of a body with a type parameter
  (`compiler/src/check/interface.rs`) finds an instance getter of
  the constraint and gives its function type. The call is an
  indirect call of that value (`check_constraint_getter_call`,
  `compiler/src/check/expr/getter_call.rs`).
- In an instance, the call through the constraint
  (`compiler/src/check/constraint_call.rs`) reads the concrete
  getter one time, before the arguments, and calls the value.

Measured.

| Item | Result |
|---|---|
| `a542` at the contract pin | S018 |
| `a542` now: interpreter, development tier, ship tier, `node` | Equal, 3 lines (`first=5 reads=1 log=MGAC`, …), each checked by hand |
| `r611` (wrong argument), `r612` (a getter of `i32`) | S100; `tsc` TS2345 and TS6234 |
| The review: 15 accepted forms (a generic class, counted results in loops of 1,000 calls with collections, a receiver that is a call, nested generics, a getter that throws) | Each tier equal to `node` |
| The review: a loop of up to 2,000,000 calls with collections | The peak resident size does not grow (ship about 2.2 MiB, development about 26.5 MiB) |
| 1,326 `.ts` files under `corpus/` and `examples/` against the pin | Only the 3 new entries differ |
| The LIR text snapshot | One new block (`a542`); each other block equal |

The round ran on codex. Phase Review (a subagent with no context):
no CRITICAL, no MAJOR, 3 MINOR, each open (§396.5).

`tools/gate.sh full` on the tree before this record:

```text
gate full 985c2299aecd6c3d851d700f86e6d604e8f4da96 dirty:11 debug 4550/0/10 release 4527/0/10 skips 2/0 clippy 5/10/13 goldens-moved 1 exit 0
```

The moved golden is the LIR text snapshot (the `a542` block).
`tools/hygiene.sh`: exit 0.

### 396.5 Open

1. `await t.g(4)` of a sync getter value through a constraint is
   rejected, as for a class receiver. The message of the body with
   the type parameter calls the getter a method
   (`await_interface_method`).
2. The tests of a wrong argument, a wrong count, a wrong result, and
   a getter that is not a function assert an error and not its code.
   `r611` and `r612` hold the code.
3. In `compiler/tests/corpus_reject.rs`, `r611` and `r612` come
   before `r610`.
