<!-- §398 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 398. A cursor that `tsc` types as `null`

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 55
(§387.6 item 1) and the backlog review at `b718da2f` (rank 5).

Problem, measured at `347f01fe` with `tsc` 5.9.2. The prelude is
`class N { v: i32 = 1; next: N | null = null; }`, and in `main`:
`let head: N | null = null;`, a lambda
`push` that stores a new `N` to `head`, and `push();`. `tsc` does not
see the store in `push`, so it types `head` as `null` after the
declaration.

| Statements after `push();` | This checker | `tsc` |
|---|---|---|
| `let cur = head; while (cur !== null) { print(cur.v); cur = cur.next; }` | accepts | TS2339 |
| `let cur: N \| null = head; while (…) { … cur = cur.next; }` | accepts | TS2339 |
| `let cur = head; const o = new N(); while (cur !== null) { print(cur.v); cur = o.next; }` | accepts | TS2322, TS2339 |
| `let cur = head; cur = new N(); print(cur.v);` | accepts | TS2322, TS18047 |
| `let cur = head; if (cur !== null) { print(cur.v); }` | S011 | TS2339 |
| `let cur = head; while (cur !== null) { print(cur.v); break; }` | S011 | TS2339 |
| `let cur = head; if (cur === null) { print("empty"); }` | accepts | accepts |
| `let cur = head; cur = null;` | accepts | accepts |
| `let cur: N \| null = head; cur = new N(); print(cur.v);` | accepts | accepts |
| `let cur = mk(); while (cur !== null) { …; cur = cur.next; }` with `mk(): N \| null` | accepts | accepts |

1. **`tsc` infers the type of a `let` with no annotation from the
   narrowed type of its initializer.** After the store of `null` that
   `tsc` sees, that type is `null`. A later store of a value whose
   type is not `null` is TS2322.
2. **A member read of a value whose `tsc` type is `never` has the type
   `never` too** (an error type), and a store of it adds nothing to the
   type of the target. So at the head of the loop, `cur` keeps the
   type `null`, and in the body `cur.v` is TS2339.
3. **This checker infers `N | null` and copies the null fact** (§378),
   and a store in the loop removes the fact at the head of the loop.
   The first four rows break design invariant 5.

### 398.1 Rules

1. **A `let` with no type annotation whose initializer is a read of a
   place with the null fact (§378) has the `tsc` type `null`.** A store
   to it of a value whose type is not `null` is rejected (S011, with
   the form: a type annotation on the binding, or `null as T | null`
   in the store of `null` to the source place, which the message names
   with its line). A store of `null` is accepted.
2. **A read of a place that has the null fact and a non-null fact
   together (§378 rule 8) gives a value of the `tsc` type `never`**, and
   so does a member read of such a value. A store of such a value to a
   place does not remove the null fact of the place.
3. **The facts at the head of a loop are a fixed point** that starts
   from the facts at the entry: a store in the body removes a null fact
   at the head only if it removes it under the facts of the head.
3a. **The store summary of a loop carries the root of each stored
    value** (`NarrowingEffects`, `compiler/src/hir/effects.rs`): if
    the value is a read of a place or a member path of a place (`cur`,
    `cur.next`, `this.cur.next`), the summary keeps that path. The
    fixed point of rule 3 is computed on the summary, with no second
    check of the body: start with the places that have the null fact
    at the entry (a local, a global, a field path such as `this.cur`
    or `l.cur`); a store to a place `Q` removes `Q` unless a prefix of
    its value path (the path itself included) is still in the set;
    repeat until the set does not change. The computation is a work
    list with an index from each place to the stores whose value path
    has it as a prefix, so its time is linear in the stores and the
    places. The places in the final set keep the null fact at the
    head. A store whose value has no root (a call, a literal, an
    operator) removes its target, as today.
4. **Each other rule of §378 holds.** A binding with a type annotation
   keeps its declared type; rule 1 does not apply to it.

### 398.2 Acceptance

1. **Red first.** At the contract pin each reject entry of item 2 is
   accepted.
2. **Reject entries** with their measured `tsc` header: the first four
   rows.
3. **An accept entry**, `corpus/accept/a544-a-cursor-that-tsc-types-as-null.ts`,
   `js-comparable: yes`: the last four rows, run; the golden checked by
   hand and against `node`.
4. Unit tests, each with a control of the same shape: rule 1 (a store
   of a value, a store of `null`, an annotated binding); rule 2 (a
   store of a member read, of a copy); rule 3 (a store of another value
   in the loop, accepted); rule 3a with a field cursor (`this.cur`,
   `l.cur`) and with a chain that needs two passes (each with a
   control that one pass gets wrong); each rejection asserts its code
   and line.
4a. A test of the cost: a loop with a chain of 1,000 copies checks in
    time linear in the chain (compare 500 and 1,000).
5. The test row `linked_list_null_copy_residual` of
   `compiler/tests/called_lambda.rs` changes to a rejection.
6. Each other accept entry keeps its golden; each example checks.
7. `tools/gate.sh full` passes.

### 398.3 Sections this one amends

- §378 (the copy of the null fact and the loop head), §387.6 item 1.

### 398.4 Phase Review

Form.

- A `let` with no annotation whose initializer is a read of a place
  with the null fact is marked in the binding data of the checker
  (`compiler/src/check/stmt.rs`, `compiler/src/check/mod.rs`); a store
  of a value that is not `null` to it is S011 (site
  `InferredNullStore`, `compiler/src/check/expr/assign.rs`). The
  message names the store of `null` to the source place and its line.
- The store summary of a loop (`NarrowingEffects`,
  `compiler/src/hir/effects.rs`) keeps the whole path of a stored
  value. The fixed point of rule 3a is a work list with an index from
  each place to the stores whose value path has it as a prefix
  (`compiler/src/check/narrowing.rs`).
- No lowering reads the facts, so no program can trap by this change.

Measured.

| Item | Result |
|---|---|
| `r617`–`r622` at the contract pin | Accepted; `tsc` TS2339, TS2322, or TS18047 each |
| `r617`–`r622` now | S011 |
| `a544`: interpreter, development tier, ship tier, `node` | Equal, 3 lines, each checked by hand |
| `compiler/tests/cursor_typed_as_null.rs` | 20 rows, each `tsc` result measured; each rejection asserts S011 and the line |
| A loop with a chain of copies | 500: 175 ms; 1,000: 538 ms (the pin: 0.51 s for 1,000; the first form: 16.5 s) |
| The checker time of the accept corpus | 5.16 s before, 5.23 s after |
| 1,346 `.ts` files under `corpus/` and `examples/` against the pin | Only `r617`–`r622` differ; no new accept |
| The review: about 60 ordinary loops (list walks, reversal, trees, `for` cursors, nested loops, `do…while`, async loops) | The result of `tsc` and of the pin |

The rounds ran on codex. The first round stopped: the loop summary
had no source of a stored value, and rule 3a was added.

Phase Review (a subagent with no context): no CRITICAL, 1 MAJOR, 6
MINOR.

- MAJOR, fixed. Rule 3a took the base binding of a stored value as
  its root, so a field cursor (`this.cur = this.cur.next`,
  `l.cur = l.cur.next`) was never kept, and its loop stayed accepted;
  `tsc` gives TS2339. The pin accepted it too. Rule 3a now keeps the
  value path and the field places (`r621`, `r622`).
- MINOR, fixed: the fixed point was cubic in the length of a chain of
  copies (16.5 s for 1,000); a test row could not fail, rule 2 had no
  row that failed, and rows asserted no code; the message named a
  store that does not give the form; a test row name.
- MINOR, open: items 1 and 2 of §398.5.
- The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full e39d962deb31157c006e2ed012c0859715c693ae dirty:25 debug 4555/0/10 release 4532/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 398.5 Open

1. *(contrived)* A loop where a lambda called at once stores a value
   to `b` and the loop copies `a = b`: the null fact of `b` stays at
   the head (older than this section), and rule 3a copies it to `a`,
   so a later inferred copy of `a` is rejected; `tsc` accepts.
2. *(contrived)* A `let` in a loop initialized from a binding that the
   loop later stores from it (`let cur = head; …; head = cur;`) is
   accepted; `tsc` gives TS7022. Older than this section (§156).
