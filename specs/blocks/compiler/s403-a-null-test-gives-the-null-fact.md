<!-- §403 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 403. A null test gives the null fact

*(Added 2026-12-04.)* Origin: `specs/tracking/backlog.md` item 55
(§384.6 item 4).

Problem, measured at `ae9c2bc4` with `tsc` 5.9.2. The prelude is
`class A { x: i32 = 7; }`, `class H { a: A | null = null; }`,
`function mk(): A | null`, and `function fill(h: H): void`, which
stores a new `A` to `h.a`.

| Statements in `main` | This checker | `tsc` |
|---|---|---|
| `let v = mk(); if (v !== null) { return; } if (v !== null) { print(v.x); }` | accepts | TS2339 |
| the same, then a lambda `() => v !== null ? v.x : 0` | accepts | TS2339 |
| `if (v === null) { if (v !== null) { print(v.x); } }` | accepts | TS2339 |
| `while (v !== null) { v = mk(); } if (v !== null) { print(v.x); }` | accepts | TS2339 |
| `h.a = mk(); if (h.a !== null) { return; } fill(h); if (h.a !== null) { print(h.a.x); }` | accepts | TS2339 |
| `if (v !== null) { return; } v = new A(); print(v.x);` | accepts | accepts |
| `if (v === null) { print("n"); } else { print(v.x); }` | accepts | accepts |

1. **`tsc` narrows a place to `null` where a test shows it is `null`**:
   the branch of `x === null`, the other branch of `x !== null`, and the
   exit of `while (x !== null)`. A later test `x !== null` then gives
   `never`, and a member read is TS2339.
2. **This checker makes the null fact only at a store of `null`**
   (§378), so a test gives no null fact. The first five rows break
   design invariant 5. The run is correct: each read is under a test.

### 403.1 Rules

1. **A null test gives the null fact of §378 to its place** where the
   test shows the place is `null`: the branch of `p === null` (and
   `p == null`), the other branch of `p !== null` (and `p != null`),
   the code after an `if` whose other branch cannot complete, and the
   exit of a loop whose condition is `p !== null`. The place is each
   place of §378 rule 1.
2. **The fact has each rule of §378**: a store ends it, a call ends a
   fact of a field path where §378 says so, and a later test with it
   is §378 rule 8 (§395 and §402 hold).
3. **The line of the fact is the line of the test** in the message.
3a. **The null fact carries its source**: a store of `null` or a test,
    with the line (`FactKind::Null`, `NullPlace`, and the inferred null
    of a binding, §398 rule 1). A copy and a join keep the source of the
    fact that they keep; a join of two sources keeps one of them. The
    message names the source: for a store, the store and the form
    `null as T | null` in it; for a test, the test and a form that works
    there (a type annotation on the binding, or a read before the
    test).

### 403.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 2 is
   accepted.
2. **Reject entries** with their measured `tsc` header: the first five
   rows.
3. **An accept entry**, `corpus/accept/a548-a-null-test-gives-the-null-fact.ts`,
   `js-comparable: yes`: the last two rows and a store after the test;
   the golden checked by hand and against `node`.
4. Unit tests, each with a control of the same shape: each test form of
   rule 1, a local, a field path, a global; rule 2 (a store ends the
   fact). Each rejection asserts its code and line.
5. Each other accept entry keeps its golden; the corpus and the
   examples give the output of the pin except the new entries.
6. `tools/gate.sh full` passes.

### 403.3 Sections this one amends

- §378 (a source of the null fact); §384.6 item 4 closes.

### 403.4 Phase Review

Form.

- The null fact carries its source, `Store(line)` or `Test(line)`
  (`compiler/src/check/narrowing_fact.rs`), in a fact, a place, the
  inferred null of a binding, and a copy and a join.
- The facts of a null test (each branch of `===`, `!==`, `==`, `!=`, the
  code after an `if` whose other branch cannot complete, the exit of a
  `while`, `do…while`, and `for` loop whose condition is `p !== null`,
  not an exit by `break`) are in `compiler/src/check/narrowing/null_test.rs`
  and `compiler/src/check/loop_flow.rs`.
- A message for a fact of a test names the test and its line, and a
  form that works there; a message for a store keeps its text.

Measured.

| Item | Result |
|---|---|
| `r634`–`r638` at the contract pin | Accepted; `tsc` TS2339 each |
| `r634`–`r638` now | S011 |
| `a548`: interpreter, development tier, ship tier, `node` | Equal, 4 lines, each checked by hand |
| `compiler/tests/null_fact_of_a_test.rs` | Each rejection asserts its code and line; each row has a control |
| The review: 82 programs (`break` and `return` in loops, `\|\|` and `&&`, `switch`, a test in a lambda, `try`, the top level, the fixed point of §398) | No program newly rejected that `tsc` accepts; no program newly accepted |
| 1,363 `.ts` files under `corpus/` and `examples/` against the pin | Only `r634`–`r638` differ |

The rounds ran on codex. The third round started after a stop: the
form had no source of a null fact, and rule 3a was added.

Phase Review (a subagent with no context): no CRITICAL, no MAJOR, 4
MINOR.

- MINOR, fixed: a message for a fact of a test named a null store and
  its form; a doc comment; no test of the exit of `do…while` and
  `for`; the line test had the test and the read on one line.
- MINOR, open: item 1 of §403.5.
- The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full 00d462610eb2255b704a4857ab87f503896e6bc4 dirty:20 debug 4568/0/10 release 4545/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 403.5 Open

1. A condition held in a binding gives no fact:
   `const isNull = v === null; if (isNull) { if (v !== null) { v.x } }`
   is accepted; `tsc` gives TS2339. Older than this section.
2. *(contrived)* In a branch where a test gives the fact,
   `let q: A | null = v; let r = true ? q : v; r = new A();` is
   rejected (the inferred copy keeps the fact, rule 3a); `tsc` accepts.
