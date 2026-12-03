<!-- §390 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 390. A default lambda captures `this` of a reference class

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 46
(§371.6 item 3) and a review of the backlog at `2b1d3b01`.

Problem, measured at `f4ca08d9` with `tsc` 5.9.2. Each program is a
method of `class H { n: i32 = 3; … }`. `tsc` accepts each row.

| Method | This checker |
|---|---|
| `run(f: () => i32 = (): i32 => this.n): i32 { return f(); }` | S009 |
| The same, and the method returns `f` | S009 |
| `each(xs: i32[], f: (x: i32) => void = (x: i32): void => { this.n += x; }): void { xs.forEach(f); }` | S009 |
| `run(k: i32 = this.n): i32 { return k; }` | accepts |

1. **The message states the reason**: "a lambda in a parameter
   default cannot capture `this`". The reason was that the default
   runs outside the frame of the method.
2. **§371 rule 5a changed the form**: a lambda literal that is the
   result of a default value owns its environment, and the
   environment retains each counted capture. `this` of a reference
   class is a reference: the environment holds it as a lambda that
   leaves holds a reference (§274).
3. **A lambda in the body of a method of a reference class captures
   `this`** (§157). The default is the same capture.
4. **`this` of a value class is an address of the receiver**, and a
   default lambda can leave the method: the rule of C24 row 15 holds.

### 390.1 Rules

1. **A lambda in a default value of a parameter of a method of a
   reference class can capture `this`.** The lambda owns its
   environment (§371 rule 5a), and the environment holds the
   reference of the receiver.
2. **The rule holds for a constructor and a method**, sync and async.
   A static method has no `this`.
2a. **In a constructor, a default lambda that captures `this` is a
    use of `this` as a value** for the check of §157: before each
    field holds a value, a store of it to a field, to an element of
    an array literal, or to a global is rejected, as a store of
    `this` is. A call of it, a call through a local, and an argument
    keep the rule of a call before each field holds a value.
3. **A method of a value class keeps the rejection** (C24 row 15),
   with its message.
4. **The lambda can leave the method**: the method returns it, or
   stores it. The receiver stays alive while the lambda holds it.
5. **The three tiers agree.**

### 390.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 is
   rejected with S009.
2. **An accept entry**,
   `corpus/accept/a539-a-default-lambda-that-reads-this.ts`,
   `js-comparable: yes`: the first three rows, with calls that pass
   the argument and calls that omit it; a constructor; an async
   method; a default lambda that the method returns, called after a
   collection with no other reference to the receiver. The golden is
   checked by hand and against `node`.
3. **A reject entry stays**: the rejection of a value class method
   with a default lambda that reads `this`. The round names the entry
   or adds `r604` with its measured `tsc` header.
4. Unit tests, each with a control of the same shape that gives the
   other result: rules 1 to 4; rule 2a with a store to a field, to
   an array literal, and to a global before the last field
   assignment (rejected), and the same store after it (accepted).
5. A test of the three tiers for rule 4: the lambda that the method
   returns reads a field after the last reference to the receiver is
   dropped and a collection runs; the value is that of `node`.
6. **The rejection tables are total** (§154): the site of the
   default lambda and its examples show a form that stays rejected
   (a value class method).
7. Each other accept entry keeps its golden.
8. `tools/gate.sh full` passes.

### 390.3 Sections this one amends

- §371.6 item 3 closes.
- C24 row 15 and C5: a default lambda of a reference class method.

### 390.4 Phase Review

Form.

- The check of a `this` capture in a lambda
  (`compiler/src/check/expr/entry.rs`) rejects a default lambda only
  for a `@ValueType` receiver (site `ThisInParameterDefaultArrow`,
  message kept). The async value class method stays S100 by its own
  site.
- The owned environment of a default lambda (§371 rule 5a) holds
  `this` as a field of the class reference type, so the collector
  traces it (`compiler/src/check/capture.rs`,
  `codegen/src/lir/defaults.rs`).
- Rule 2a: the check of a use of `this` before each field holds a
  value (`compiler/src/check/receiver_capture.rs`) reports a store
  of a value that carries the receiver to a field, to an element of
  an array literal, or to a global, as a store of `this`.
- `r357` and `r358` show a `@ValueType` receiver now; `r604` is new.

Measured.

| Item | Result |
|---|---|
| `a539` at the contract pin | 5 × S009 |
| `a539`: interpreter, development tier, ship tier, `node` | Equal, 8 lines, each line checked by hand |
| A returned default lambda, the receiver dropped, a collection and churn, then the call; three tiers | `42` in each, equal to `node` |
| 1,323 `.ts` files under `corpus/` and `examples/` against the pin | `a539` accepted; message text of `r357`, `r358`, `r604` |
| `tsc` 5.9.2: each unit program, the controls, `a539`, `r604` | Accepts |
| The LIR text snapshot | One new block (`a539`); each other block equal |
| The cost of the new tests | 0.01 s (unit), 0.61 s (one C build) |

The rounds ran on codex. Phase Review (a subagent with no context):
no CRITICAL, 1 MAJOR, 2 MINOR.

- MAJOR, fixed (rule 2a). A constructor default lambda that reads a
  field stored to `this.cb`, to `[f]`, or to a global, and called
  through it before the field held a value, was accepted. The
  development tier stopped on signal 11, the ship tier exited 1, and
  `node` gave a TypeError. The check followed the receiver only
  through locals. Each of the three stores before the last field
  assignment is rejected now, and each store after it is accepted
  (12 unit rows). Rule 2a also rejects a store before the field
  assignment with the call after it; a store of `this` is rejected
  the same way.
- MINOR, open: item 1 of §390.5.
- MINOR, fixed: a unit row for the inferred reference form; churn
  after the collection in the test of three tiers.
- The fix of rule 2a has no second review. Each probe of the review
  is rejected, and the controls are accepted.

The review measured 30 more forms of the lifetime of a default
lambda (a field, an array, a `Map`, a global, a temporary receiver, a
cycle with the receiver, 1,000 calls with collections, an async
method across a suspension, a worker). Each tier was equal to `node`.

`tools/gate.sh full` on the tree before this record:

```text
gate full 71a4d052b2e21e6e4972e15629bbe98716c603fc dirty:20 debug 4521/0/10 release 4498/0/10 skips 2/0 clippy 5/10/13 goldens-moved 1 exit 0
```

The moved golden is the LIR text snapshot (the `a539` block).
`tools/hygiene.sh`: exit 0.

### 390.5 Open

1. A lambda passed as an argument in a default value
   (`f = new Holder((): string => this.s).cb`, `f = id(() => this.s)`)
   is S009 "requires a clean argument"; `f: Holder = new Holder(…)`
   is accepted. `tsc` accepts each. It errs toward rejection.
