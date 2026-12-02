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

- A static initializer, and an initializer of a global with no
  type annotation. The checker reads each with no carried fact: a
  read of `gt.x` there is S011, and `tsc` accepts.
- A fact of a global in a function body after a declaration at the
  top level.
