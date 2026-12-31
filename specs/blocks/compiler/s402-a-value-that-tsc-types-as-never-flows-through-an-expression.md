<!-- §402 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 402. A value that `tsc` types as `never` flows through an expression

*(Added 2026-12-04.)* Origin: `specs/tracking/backlog.md` item 57
(§395.6).

Problem, measured at `1c35cbc6` with `tsc` 5.9.2. The prelude is
`class A { x: i32 = 7; }`, `class H { a: A | null = null; }`,
`function fill(h: H): void { h.a = new A(); }`, and
`function id<T>(v: T): T { return v; }`. Each form is in
`h.a = null; fill(h); if (h.a !== null) { … }`, where `tsc` types `h.a`
as `never` (§395).

| Form | This checker | `tsc` |
|---|---|---|
| `return c ? h.a : o;` (result `A`) | S011 | accepts |
| `const v = c ? h.a : o; return v.x;` | S011 | accepts |
| `return (c ? h.a : o).x;` | S011 | accepts |
| `return h.a ?? o;` | S011 | accepts |
| `const xs: A[] = [o]; xs[0] = h.a; return xs[0].x;` | S011 | accepts |
| `const v: A = id(h.a); return v.x;` | S011 | accepts |
| `return id(h.a).x;` | S011 | TS2339 |
| `return (h.a ?? o).x;` | S011 | TS2339 |
| `const v = c ? h.a : h.a; return v.x;` | S011 | TS2339 |
| `const v = c ? h.a : null; if (v !== null) { return v.x; }` | S011 | TS2339 |
| `const xs: (A \| null)[] = [o]; xs[0] = h.a; const y = xs[0]; if (y !== null) { return y.x; }` | S011 | TS2339 |
| `let v: A \| null = o; v = h.a; if (v !== null) { return v.x; }` | S011 | TS2339 |

1. **`tsc` gives an expression the type `never` where each value that
   it can have is `never`**: a conditional whose arms are each
   `never`, a generic call that infers its type parameter from a
   `never` argument only. A union with `never` drops it: `c ? h.a : o`
   has the type of `o`. A `??` keeps the type of its left operand where
   that type cannot be null, so `h.a ?? o` is `never`.
2. **A store of a `never` value narrows the target to `never`** if the
   declared type of the target is a union (`A | null`); a target of a
   type that is not a union (`A`, an element of `A[]`) is not narrowed.
3. **§395 accepts a read of such a place only where it meets a
   declared type**, so each row above is S011. The first six rows
   are forms that `tsc` accepts.

### 402.1 Rules

1. **The checker marks an expression `never`** if it is a read of a
   place with the facts of §378 rule 8; a conditional `c ? x : y` whose
   two arms are `never`; a `??` whose left operand is `never` (`tsc`
   keeps the type of a left operand that cannot be null, so
   `h.a ?? o` is `never` whatever `o` is); or a call of a generic function whose
   declared result type is a type parameter `T` (no other type around
   it) that the call infers from `never` arguments only. A read of
   such a place as an argument of a generic call whose result type is
   another type (`i32`, `T[]`, `T | null`) stays S011 (§395 rule 2): the
   checker has no type `never` to put in `T[]`, and `tsc` rejects
   `wrap(h.a)[0].x` (TS2339) and `(c ? count(h.a) : o).x`. The residual
   errs toward rejection (rule 5).
2. **An arm that is `never` adds no fact to the result** of `?:`, and
   its read is not S011 there. **The type of the result is the
   ordinary join of the types of the operands** in this checker (each
   rule of the join holds): at run time the operand holds a value of
   its own type, not `never`. So `c ? h.a : o` with `o: A` has the type
   `A`; with `o: B` it stays rejected (no common type), although `tsc`
   accepts it and `node` reads a field that the `A` value does not have.
   **A `?:` whose other arm is `null` stays S011** at the read (rule 5):
   `c ? h.a : null` is `null` for `tsc`, and the result would need the
   null fact. A `??` whose right operand is `never` and whose left
   operand can be null has the type of the join.
3. **A `never` expression is accepted where it meets a declared type**
   (§395 rule 1, which this rule extends to the expressions of rule 1),
   and a member read, a call, or an element read of it stays S011.
4. **A store of a `never` value to a target whose declared type is not
   a union** (a field or an element of type `A`) is accepted and gives
   no fact. **A store of it to a field or a binding whose declared type
   is a union** gives the target the facts of §378 rule 8, and a member
   read of the target stays S011. **A store of it to an element whose
   declared type is a union stays S011** (§395 rule 1b): an element with
   an index that can change is not a place of §378, so it cannot keep
   the fact.
5. **A form that this section does not name stays S011.** The residual
   errs toward rejection; it is not a defect of this section.

### 402.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 gets
   S011.
2. **An accept entry**, `corpus/accept/a547-a-never-value-in-an-expression.ts`,
   `js-comparable: yes`: the first six rows, run; the golden checked
   by hand and against `node`.
3. **Reject entries** with their measured `tsc` header, for each of the
   last six rows that this checker rejects at the member read where
   `tsc` rejects. A row that this checker rejects at an earlier read or
   store (a `tsc`-clean point of a program that `tsc` rejects later) is
   a unit row only: its diagnostic has the divergence text of a form
   that `tsc` accepts, and §79 rule 4 forbids that text in an entry
   that `tsc` rejects.
4. Unit tests, each with a control of the same shape: rules 1 to 4.
   Each rejection asserts its code and line.
5. The rejection tables are total (§154).
6. Each other accept entry keeps its golden.
7. `tools/gate.sh full` passes.

### 402.3 Sections this one amends

- §395 rules 1, 1b, and 2; §395.3 item 1 and §395.6 items 1 and 2
  close.

### 402.4 Phase Review

Form.

- The checker keeps the set of `never` expressions by source position
  *(by the extent of the expression since §452 rule 6a)*
  in the context of a function (`never_values`,
  `compiler/src/check/mod.rs`). A read of a place with the facts of
  §378 rule 8 enters it; `?:` with two `never` arms, `??` with a `never`
  left operand, and a generic call whose result type is a type
  parameter inferred from `never` arguments only enter it
  (`compiler/src/check/expr/conditional.rs`, `operator.rs`,
  `compiler/src/check/inference.rs`).
- A `never` arm of `?:` adds no fact (`compiler/src/check/narrowing.rs`);
  the type of the result is the ordinary join.
- A store of a `never` value follows rule 4 (`compiler/src/check/expr/assign.rs`).
- The count test of §398 counts the steps of the work list of rule 3a
  (`compiler/src/check/narrowing/cost_tests.rs`): 501 steps for 500
  copies, 1,001 for 1,000. It replaced a ratio of wall times that failed
  one time under the load of the suite.

Measured.

| Item | Result |
|---|---|
| `a547` at the contract pin | S011 at each of 6 reads |
| `a547` now: interpreter, development tier, ship tier, `node` | Equal, 12 lines, each checked by hand |
| `r628`, `r632`, `r633` | S011 at the member read; `tsc` TS2339 each |
| `compiler/tests/never_value_in_an_expression.rs` | 29 rows, each with a control; each rejection asserts its code and line |
| The review: 2,400 programs (16 shapes, 10 operand pairs, 15 uses) | After the fix of `??`, no program that `tsc` rejects is accepted; 780 accepted functions give the output of `node` in the development tier |
| 1,357 `.ts` files under `corpus/` and `examples/` against the pin | `a547` accepted; the text of `r610`, `r628`, `r633` |

The rounds ran on codex. The coding agent stopped six times, each
correctly: four times on a rule of this contract that the form could
not carry or that was unsound (a `never` inside `T[]`; an element with
an index that can change; the type of a join with a `never` arm, where
the run reads a field that the value does not have; a reject entry
whose diagnostic is at a point that `tsc` accepts, against §79 rule 4),
and two times on a defect of its own implementation under a stop rule
of the handoff that named such a defect. The contract changed at each
of the four. The residual (rule 5) errs toward rejection.

Phase Review (a subagent with no context): no CRITICAL, 1 MAJOR, 4
MINOR.

- MAJOR, fixed. Rule 1 said that `h.a ?? o` has the type of `o`; `tsc`
  keeps the type `never` of a left operand that cannot be null. The
  checker accepted `(h.a ?? o).x` and 43 more forms that `tsc` rejects;
  the pin rejected each. The contract measured only `return h.a ?? o;`,
  which does not show the type of the result. Rule 1 now makes the
  `??` `never` (`r633`).
- MINOR, fixed: a map index in library code; a comment; the timing
  test of §398.
- MINOR, open: item 1 of §402.5.
- The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full 41c9445bcbec2c26465a3a95b71b6039ff7b2a27 dirty:18 debug 4565/0/10 release 4542/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 402.5 Open

1. *(Closed by §452 rule 6a.)* A mark is keyed by the start position, which a `??`,
   a `?:`, and a call share with their first operand. The review found
   only more rejections from it.
2. The residual of rule 5: a `?:` whose other arm is `null`, a store
   to an element of a union type, an argument of a generic call whose
   result type is not its type parameter. `tsc` accepts each where the
   value meets a declared type (backlog item 57).
3. `compiler/src/check/narrowing.rs` is near 2,000 lines.
