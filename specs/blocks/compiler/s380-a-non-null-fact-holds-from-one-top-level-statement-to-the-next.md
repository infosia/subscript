<!-- §380 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 380. A non-null fact holds from one top-level statement to the next

*(Added 2026-12-02.)* Origin: `specs/tracking/backlog.md` item 56
(§379.4, the third item).

Problem, measured at `2ed9cee1` with `tsc` 5.9.2 (`class A { x: i32
= 1; }`, `mk()` returns `A | null`, `note()` is a function with no
parameter, `class H { a: A | null = null; }`). Each program is the
top level of a module. `tsc` accepts each row.

| Program | This checker |
|---|---|
| `let gt: A \| null = mk(); gt = new A(); print(`${gt.x}`);` | S011 |
| `let gt: A \| null = mk(); if (gt === null) { gt = new A(); } print(`${gt.x}`);` | S011 |
| `let gt: A \| null = new A(); print(`${gt.x}`);` | S011 |
| `const gc: A \| null = new A(); print(`${gc.x}`);` | S011 |
| `const h = new H(); h.a = new A(); print(`${h.a.x}`);` | S011 |
| `let gt: A \| null = mk(); gt = new A(); const v: i32 = gt.x;` | S011 |
| `const gc: A \| null = mk(); if (gc !== null) { print(`${gc.x}`); }` | accepts |
| `let gt: A \| null = mk(); gt = new A(); note(); print(`${gt.x}`);` | S011 |
| In a function: `gt = new A(); print(`${gt.x}`);` | accepts |
| In a function: `gt = new A(); note(); print(`${gt.x}`);` | S011 |

1. **The cause is that of §379**: each statement and each global
   declaration at the top level has a check context of its own. A
   non-null fact of a global holds in one statement only.
2. **The first six rows are usual setup code**: a default for a
   value that can be null, then a use.
3. **The last two rows show the rule of a function body**: a fact
   of a global ends at a call (C17), because the function that the
   call runs can store to the global. The eighth row stays S011 by
   the same rule.

### 380.1 Rules

1. **A fact of a place with a global root goes from one top-level
   statement to the next**: a non-null fact, as the null fact does
   (§379 rule 1). The places are those of §379: a global, a static
   field, and a field path of a module `const`.
2. **A declaration of a module global gives the fact** that a
   declaration of a local gives (§162): a non-null initializer for
   a nullable type.
3. **Each rule that ends a fact in a function body ends it at the
   top level**: a store, a call (C17), a loop, and a lambda. A
   module `const` is not a shared location: its fact holds after a
   call, as in a function body.
4. **A declaration at the top level that runs code ends each
   carried non-null fact, if the code can store to a global**: a
   class declaration with a static initializer or a static block.
   A function declaration runs no code.
5. **A function body starts with no fact of a global**, as today.
6. **The null fact keeps the rules of §378 and §379.**
7. **No lowering changes.**

### 380.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected with S011 at each read.
2. **An accept entry**,
   `corpus/accept/a533-a-default-for-a-module-global-then-a-use.ts`,
   `js-comparable: yes`: the first six rows of the table, with
   output. The golden is checked by hand. `tsc` accepts the entry.
3. **A reject entry**, `r591`: the eighth row (S011; `tsc`
   accepts, measured). The header names C17.
4. Unit tests with the `tsc` 5.9.2 result of each row as data, each
   with a control of the same shape that gives the other result:
   the ten rows; a store of a nullable value between (S011); a
   function declaration between (accepted); a class declaration
   with a static initializer that calls a function between (S011),
   and with no static member (accepted); a fact from a test with an
   early exit form that the top level permits; a fact made in a
   block or in a loop body and read after it; two modules, with no
   fact from the other module. The round runs `tsc` on each
   program. If a program is accepted here and rejected by `tsc`,
   the round stops and reports it.
5. A test of soundness in the three tiers is not needed: no
   lowering changes. The unit tests of rule 3 and rule 4 hold the
   programs where the global is null at the read (`node` stops
   there): each is S011.
6. Each accept entry of the corpus and each example keeps its
   `check` result and its golden. The LIR text snapshot does not
   move.
7. `tools/gate.sh full` passes.

### 380.3 Sections this one amends

- §379.4, the third item, closes.

### 380.4 Not in this section

- *(The second part is closed by §418; a static initializer keeps
  this result, as `tsc` does.)* A static initializer, and an initializer of a global with no
  type annotation. The checker reads each with no carried fact: a
  read of `gt.x` there is S011, and `tsc` accepts.
- A fact of a global in a function body after a declaration at the
  top level.

### 380.5 Phase Review

Form.

- The check of the top-level statements of a file holds the facts
  of the places with a global root: the null facts of §379, the
  non-null facts, and the notes that a fact of a shared location
  ended (`TopLevelFacts`, `compiler/src/check/top_level_facts.rs`).
  A fact keeps its shared flag, so the flow of the next statement
  ends it as the flow of a function body does.
- A declaration of a global and a declaration of a local call one
  function for the fact of a non-null initializer
  (`initializer_gives_non_null`).
- A class declaration applies the narrowing effects of each static
  initializer to the carried facts, with the function that a
  function body uses. A static block and a static member of a
  generic class are S100.

Measured.

| Item | Result |
|---|---|
| `a533` at the contract pin | S011 at each of the 6 reads |
| `a533` after | 7 lines, equal to `node` 24.22.1, correct by hand; `tsc` accepts |
| `r591` | S011 at line 24, with the reason of C17; `tsc` accepts. The pin gives S011 at the same place with no reason: the entry is a guard, not a Red entry |
| `tsc` 5.9.2 on the 46 rows of the test file | Equal to the recorded column; no row is accepted here and rejected by `tsc` |
| Programs with a null global at the read (15 of the round, about 40 of the review): a call, a hoisted function, a static initializer with a call, a `new`, a store, or a getter, a declaration with a call, a getter, a setter, `forEach`, `sort`, a generator, an alias store, a later turn of a loop, `try` | S011 for each |
| Accepted forms: a `while` that fills, `??=`, a `switch` with a store in each arm, a `const` global after a call | The output of `run` is that of `node` |
| The null fact programs of §379, and 6 programs with a local | The result of the pin |
| `check` of each `.ts` file of the corpus and the examples, against the pin | Difference: `a533` only |
| The LIR text snapshot and each golden | Not moved |
| `check` of the largest corpus entry, debug, mean of 20 | 12.0 ms at the pin, 12.5 ms after |
| `compiler/tests/fact_at_the_top_level.rs` | 7 tests, 50 checker calls, 0.05 s |

Phase Review (a subagent with no context): no CRITICAL, no MAJOR,
2 MINOR, open (§380.6). The review found no accepted program with
a null global at the read, and no program that this checker accepts
and `tsc` rejects.

The first form of §380.4 stated that a fact of a module `const`
ends at a call. That was not measured and was wrong: a module
`const` is not a shared location (C17), at the pin too. Rule 3 has
the correct statement.

`tools/gate.sh full` on the tree before this record:

```text
gate full 810cfbf92bfa391f071edf3475c3b0d700dc16c9 dirty:13 debug 4477/0/10 release 4454/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 380.6 Open

1. `r591` is not Red at the pin (see the table).
2. *(contrived)* The reason text of C17 states that TypeScript
   accepts the program. After a lambda called at once that stores
   null, `tsc` rejects the read (TS18047). The same text is in a
   function body. Older than this section.
3. The items of §380.4.
