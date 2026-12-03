<!-- §394 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 394. A skipped right operand gives no fact

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 62 and
the backlog review at `b718da2f` (rank 1).

Problem, measured at `b718da2f` with `tsc` 5.9.2. The prelude is
`class A { x: i32 = 7; }` and `class H { a: A | null = null; … }`.

| Statement before `return h.a;` (result type `A`) | This checker | `tsc` |
|---|---|---|
| `other ?? (h.a = new A());` | accepts; the development tier stops with `trap [null-narrowing]` when `other` is not null | TS2322 |
| `const z = o ?? (h.a = new A());` | accepts | TS2322 |
| `h.b &&= ((h.a = new A()) !== null);` | accepts | TS2322 |
| `h.b \|\|= ((h.a = new A()) !== null);` | accepts | TS2322 |
| `h.n ??= (h.a = new A());` | accepts | TS2322 |
| `r?.m(h.a = new A());` | S005 | TS2322 |
| `c && ((h.a = new A()) !== null);`, `c ? (h.a = new A()) : null;` | S005 | TS2322 |

| Statement after `h.a = new A();`, before `h.a !== null ? h.a.x : 0` | This checker | `tsc` |
|---|---|---|
| `other ?? (h.a = null);`, `r?.m(h.a = null);`, and the three logical assignments | S011 | accepts |

1. **The right operand of `??`, `&&=`, `||=`, and `??=`, and an
   argument of an optional call, run only on one path.** The checker
   checks the right operand of `??` and of the three logical
   assignments in the flow of the expression, and keeps its facts as
   if the operand always runs.
2. **A fact that only the operand gives is false on the other
   path.** A non-null fact then accepts a program that `tsc` rejects
   (invariant 5), and the access traps. A null fact rejects a program
   that `tsc` accepts.
3. **`&&`, `||`, and `?:` join their paths already**
   (`compiler/src/check/expr/operator.rs`, the join of a logical
   right operand). An optional call joins the non-null direction and
   not the null direction.

### 394.1 Rules

1. **After `a ?? b`, the flow is the join of two paths**: the path
   that checks `b` after `a`, and the path that skips it. A fact
   holds after the expression only if it holds on each path. A fact
   that a call or a store in `b` removes is removed.
1a. **The path that skips `b` knows that `a` is not null.** If `a`
    is a place (a local, a global, a field path, `this.f`), or an
    assignment `(p = e)` to a place `p`, the skipped path has the
    non-null fact of that place, as the skipped path of `p ??= b`
    has. So `h.a ?? (h.a = new A()); return h.a.x;` is accepted: each
    path gives the non-null fact of `h.a`.
2. **Rule 1 holds for `x &&= b`, `x ||= b`, and `x ??= b`**, and for
   the arguments of a call `r?.m(…)`, where the skip is the null
   receiver. A call `r?.(…)` of a nullable function value stays
   rejected (S100) by its own site.
3. **The order of evaluation and the HIR do not change.**
4. **A store in a skipped operand gives no null fact and no non-null
   fact** after the expression, unless the other path gives the same
   fact.

### 394.2 Acceptance

1. **Red first.** At the contract pin, each accept entry of item 3
   gets S011, and each reject entry of item 2 is accepted.
2. **Reject entries** (S011 or S005, as the checker gives a null read
   of `h.a` against the result type `A`), each with its measured
   `tsc` header: the first five rows of the first table, as one or
   more entries `r605`…; each states the trap at the pin in its
   purpose line.
3. **An accept entry**, `corpus/accept/a540-a-skipped-right-operand.ts`,
   `js-comparable: yes`: each row of the second table, each run with
   the operand run and with it skipped; the golden checked by hand
   and against `node`.
4. Unit tests, each with a control of the same shape: rule 1 for
   `??` in a statement and in an initializer; rule 2 for each form; a
   fact that holds on both paths (a store before the expression)
   stays; a call in the skipped operand removes a fact; rule 1a for
   a local, a global, a field path, `this.f`, an initializer
   (`const y = h.a ?? (h.a = new A())`), and an assignment on the
   left (`(h.a = mk()) ?? (h.a = new A())`), each with a control
   whose right operand stores to another place.
5. The rejection tables are total (§154).
6. Each other accept entry keeps its golden.
7. `tools/gate.sh full` passes.

### 394.3 Sections this one amends

- The flow of `??` (§378 and the sections it names), of the logical
  assignments, and of an optional call.

### 394.4 Phase Review

Form.

- `check_nullish` (`compiler/src/check/expr/operator.rs`), the
  logical assignments (`compiler/src/check/expr/logical_assign.rs`),
  and the arguments of an optional call save the flow after the left
  operand or the receiver, check the operand once, and join its exit
  with the saved flow (`join_skipped_operand`,
  `compiler/src/check/narrowing.rs`, through the join of flow edges:
  the facts, the notes, and the causes of a `finally`).
- Rule 1a: the saved flow of `??` and of `??=` gets the non-null fact
  of the left place, or of `p` for a left `(p = e)`.
- The HIR and the order of evaluation do not change.

Measured.

| Item | Result |
|---|---|
| `r605`–`r609` at the contract pin | Accepted; `tsc` TS2322 each; the pin traps at the return |
| `r605`–`r609` now | S005 at the return |
| `a540` at the pin | S011 at each of 6 reads |
| `a540` now: interpreter, development tier, ship tier, `node` | Equal, 6 lines, each checked by hand |
| `compiler/tests/skipped_operand_fact.rs` | 42 rows, each with a control; each `tsc` column measured |
| 1,329 `.ts` files under `corpus/` and `examples/` against the pin | Only the 6 new entries differ |

The rounds ran on codex. Phase Review (a subagent with no context):
no CRITICAL, 1 MAJOR, 4 MINOR, each fixed.

- MAJOR, fixed (rule 1a). The saved flow of `??` had no non-null fact
  of the left place, so `h.a ?? (h.a = new A()); return h.a.x;` and 6
  more forms of a lazy initialization became S011. `tsc` and the pin
  accept them.
- MINOR, fixed: a comment that cited rule 4; a test row that rejects
  a form that `tsc` accepts and did not cite C17; an import position;
  a test comment on the §378.4 residuals.
- The review found no accepted program that `tsc` rejects or that
  traps. The pin trapped in a loop, a lambda, an `await`, and a
  generator with a store in `??`, and the development tier stopped
  on `r.p?.m(v = new A()); v.x` and `v ??= (k = new A()); k.x`; each
  is S011 now.
- The fix of rule 1a has no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full a1d05d24e36957a59380e0d36f0a39eeed5d47d9 dirty:15 debug 4541/0/10 release 4518/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 394.5 Open

1. `const y = (h.a ??= new A()); h.a.x` is rejected (§199.1 rule 4).
   `tsc` accepts. Older than this section.
