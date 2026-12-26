<!-- §379 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 379. The null fact holds at the top level of a module

*(Added 2026-12-02.)* Origin: `specs/tracking/backlog.md` item 54
(§378.4, the second item).

Problem, measured at `1f9d03fa` with `tsc` 5.9.2 (`class A { x: i32
= 1; }`, `mk()` returns `A | null`, `class H { a: A | null = null;
}`, `fl()` stores `mk()` to the place). Each program is the top
level of a module.

| Program | This checker | `tsc` |
|---|---|---|
| `let gt: A \| null = null; fl(); if (gt !== null) { print(`${gt.x}`); }` | accepts | TS2339 |
| `let gt: A \| null = mk(); gt = null; fl(); if (gt !== null) { … gt.x … }` | accepts | TS2339 |
| `const h = new H(); h.a = null; fl(); if (h.a !== null) { … h.a.x … }` | accepts | TS2339 |
| `let gt: A \| null = null as A \| null; fl(); if (gt !== null) { … gt.x … }` | accepts | accepts |
| `let gt: A \| null = null; gt = mk(); if (gt !== null) { … gt.x … }` | accepts | accepts |
| `let gt: A \| null = null;` at the top level, and `fl(); if (gt !== null) { … gt.x … }` in a function | accepts | accepts |

1. **The first three rows break design invariant 5.** The flow of
   the null fact (§378) reads function bodies only.
2. **For `tsc`, the top level of a module is one flow.** A
   declaration with the `null` literal is in that flow, and it
   gives the fact to the statements after it. A function body
   starts with no fact (§378 rule 7), as the last row shows.

### 379.1 Rules

1. **The statements at the top level of a module are a flow for
   the null fact**, with the rules of §378 for a store, a copy, a
   join, a call, and a read.
2. **A declaration of a module global with the `null` literal, or
   with a copy of a place that has the fact, gives the fact** to
   the statements after it at the top level.
3. **A function body starts with no null fact** (§378 rule 7). A
   declaration at the top level gives no fact in a function.
4. **The message and the class** are those of §378 rule 9.
5. **No lowering changes.**

### 379.2 Acceptance

1. **Red first.** At the contract pin the reject entry of item 3 is
   accepted.
2. **An accept entry**,
   `corpus/accept/a532-null-as-in-a-module-global.ts`,
   `js-comparable: yes`: the last three rows of the table, with
   output. The golden is checked by hand. `tsc` accepts the entry.
3. **A reject entry**, `r590`: the first row (the diagnostic of
   §378 rule 9; `tsc` TS2339, measured).
4. Unit tests with the `tsc` 5.9.2 result of each row as data, each
   with a control: the six rows; a store of null on one arm of an
   `if` at the top level (no fact); a loop at the top level with a
   store in its body; a field of a module `const` object; a copy
   between two globals. The round runs `tsc` on each program. If a
   program is accepted here and rejected by `tsc`, the round stops
   and reports it.
5. Each accept entry of the corpus and each example keeps its
   `check` result and its golden. The LIR text snapshot does not
   move.
6. `tools/gate.sh full` passes.

### 379.3 Sections this one amends

- §378.4, the second item, closes.

### 379.4 Not in this section

- *(Closed by §418.)* An initializer of a module global with no type annotation. The
  checker reads it before the top-level flow: `const v = gt !== null
  ? gt.x : 0;` after `let gt: A | null = null;` is accepted, and
  `tsc` gives TS2339. With a type annotation it is rejected.
- A lambda that is not called at once and reads a place that has
  the null fact and no later write. Its body starts with no fact
  (§378 rule 7): `const f = (): i32 => gt !== null ? gt.x : 0;` is
  accepted, and `tsc` gives TS2339. The same holds for a local in a
  function.
- A non-null fact does not go from one top-level statement to the
  next: `gt = new A(); print(`${gt.x}`);` at the top level is S011,
  and `tsc` accepts. Older than this section.

### 379.5 Phase Review

Form.

- The cause: each statement and each global declaration at the top
  level had a check context of its own, so no fact went from one to
  the next.
- The check of the top-level statements of a file holds the null
  facts of the places with a global root: a global, a static field,
  and a field path of a module `const`
  (`compiler/src/check/bodies.rs`). Each statement starts with them
  and gives its own back. A function declaration and a class
  declaration do not read them and do not change them.
- A declaration of a global reads the fact of its source, applies
  the stores of its initializer, and gives the fact
  (`Checker::declare_top_level_global`,
  `compiler/src/check/narrowing.rs`).
- A global has one key form at the top level and in a function
  (`global_path_key`).

Measured.

| Item | Result |
|---|---|
| `r590` at the contract pin | Accepted |
| `r590` after | S011 at line 20 with the message of §378 rule 9; `tsc` 5.9.2 gives TS2339 |
| `a532` | 4 lines, correct by hand; accepted at the pin and after; `tsc` accepts |
| `tsc` 5.9.2 on the 28 rows of the tests | Equal to the recorded column; no row is accepted here and rejected by `tsc` |
| The review: 136 programs of one, two, and three modules | No program that `tsc` and the pin accept is rejected, with the exception of the reads of §378.4, the fourth item |
| A global declared with null and read in a function, a method, a field initializer, a default value, a callback, a generator, or an async function | Accepted, as at the pin |
| A fact from another module | None |
| `check` of 1,303 files of the corpus and the examples, against the pin | Difference: `r590` only |
| The LIR text snapshot and each golden | Not moved |
| `check` of the largest corpus entry, debug, mean of 20 | 13.0 ms at the pin, 13.1 ms after |
| `compiler/tests/null_fact_at_the_top_level.rs` | 5 tests, 27 checker calls, 0.05 s |

Phase Review (a subagent with no context): no CRITICAL, no MAJOR,
5 MINOR. One is fixed: a doc line above the wrong item. Three are
the items of §379.4. One is open (§379.6).

`tools/gate.sh full` on the tree before this record:

```text
gate full 59064131ae18a14e3f74b3a338a5fa2cf9181a69 dirty:12 debug 4470/0/10 release 4447/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 379.6 Open

1. *(contrived)* A top-level statement that is rejected with S100
   does not give its store to the flow, and a later read can give a
   second diagnostic.
2. The items of §379.4. The first and the second are forms that the
   checker accepts and `tsc` rejects.
