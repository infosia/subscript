<!-- §395 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 395. A read that `tsc` types as `never` meets a declared type

*(Added 2026-12-03.)* Origin: `specs/tracking/backlog.md` item 57 and
the backlog review at `b718da2f` (rank 2).

Problem, measured at `4f924a62` with `tsc` 5.9.2. The prelude is
`class A { x: i32 = 7; }`, `class H { a: A | null = null; }`,
`function fill(h: H): void { h.a = new A(); }`, and
`function id<T>(v: T): T { return v; }`. Each form is in
`h.a = null; fill(h); if (h.a !== null) { … }`.

| Form | This checker | `tsc` |
|---|---|---|
| `return h.a === o;`, `o === h.a`, `!==`, `==`, `if (h.a === o)` | S011 | accepts |
| `return take(h.a);` with `take(a: A): i32` | S011 | accepts |
| `const v: A = h.a;` | S011 | accepts |
| `xs.push(h.a)` with `xs: A[]` | S011 | accepts |
| `k.a = h.a;` | S011 | accepts |
| `return true ? h.a : null;` with the result type `A \| null` | S011 | accepts |
| `return h.a.x;` | S011 | TS2339 |
| `const v = h.a; return v.x;` | S011 | TS2339 |
| `return id(h.a).x;` | S011 | TS2339 |

1. **`tsc` types the place as `never` there.** The store of null
   gives the type `null`, `tsc` does not see the store in `fill`,
   and the test removes `null`.
2. **A value of type `never` fits each declared type.** So `tsc`
   accepts each use that meets a type that the program declares: an
   operand of an equality operator, an argument of a parameter, an
   annotated binding, a store to a field or an element.
3. **`tsc` rejects a member read of `never`** (TS2339), and the type
   `never` flows on through an inferred binding, a generic call, and
   an expression whose type is that of the read.
4. **The run is correct.** The test `h.a !== null` reads the real
   value, so in the body `h.a` holds an `A`.
5. **§378 rule 8 rejects each read** of such a place (S011), and §383
   accepts a direct return of it. The rejection is wider than the
   rule of `tsc`.

### 395.1 Rules

1. **A read of a place with the fact of §378 rule 8 is accepted at a
   declared type.** A declared type is one of these:
   - an operand of `===`, `!==`, `==`, or `!=` (the result is
     `boolean`);
   - an argument of a parameter whose type has no type parameter
     that the call infers;
   - the initializer of a binding with a type annotation;
   - the value of a store to a field or to a binding with a declared
     type;
   - the direct operand of a return (§383);
   - a template span, an operand of a string `+`, and an absence
     comparison with the `undefined` token (§452 rules 3a and 6d).
   - the tested operand of a truth test, for a type with no false
     value (§454 rule 1).

   The ordinary check of the use runs with the type of the place.
1a. **An equality with such an operand narrows nothing.** `tsc`
    types the operand as `never`, and its equality narrowing keeps
    each type of the other operand. So the comparison gives no fact
    of §219.1 rule 4 to the other operand, in each branch: after
    `if (h.a === o)`, `o` keeps the type `A | null`.
1b. **A store to an element is not a use of rule 1.** The element
    keeps no null fact, and `tsc` types it as `never` after the store,
    so a copy of the element would be accepted where `tsc` rejects its
    member read. The store stays S011 (rule 2).
2. **Each other read stays S011**: a member read, a call, an element
   read, a store to an element, an inferred binding *(an inferred
   `const` copy and a `switch` subject are accepted since §453)*,
   an argument of a generic parameter that
   the call infers, and an operand whose result type comes from the
   read (`?:`, `??`, `||`, `&&`, a parenthesized expression that is
   not a direct operand of rule 1).
3. **The message of S011 states the uses of rule 1.**

### 395.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 gets
   S011.
2. **An accept entry**, `corpus/accept/a541-a-read-that-tsc-types-as-never.ts`,
   `js-comparable: yes`: each use of rule 1 (the first five rows of
   the table), with the output of each use; the golden checked by hand and against
   `node`.
3. **Reject entries** with their measured `tsc` header: the member
   read, the inferred copy, the generic call (one entry each, or the
   existing entries of §378 if they hold the form; the round names
   them).
4. Unit tests, each with a control of the same shape: each use of
   rule 1, and its control of rule 2; rule 1a for `===`, `!==`, `==`,
   each operand order, a field operand, and a `this` field, each with
   a read of the other operand after the comparison (S100 or the
   null error of the other operand, as for a plain `A | null`);
   rule 1b.
5. The rejection tables are total (§154): the examples of S011 show
   a form of rule 2.
6. Each other accept entry keeps its golden.
7. `tools/gate.sh full` passes.

### 395.3 Open at the start

1. *(Narrowed by §402, 2026-12-04: a `?:` with a `never` arm and another arm that is not `null` is accepted.)* `return true ? h.a : null;` with a declared result type stays S011
   (rule 2): the type of the conditional comes from the read. `tsc`
   accepts it. A conditional that is the direct operand of a return
   or of an annotated binding meets a declared type; it needs a rule
   for each arm.

### 395.4 Sections this one amends

- §378 rule 8: the uses of rule 1 are accepted.
- §383: a return is one use of rule 1.
- C24 or C17 rows that name the read (the round names them).

### 395.5 Phase Review

Form.

- Each use of rule 1 has a `TypedUse` marker at the site that knows
  the declared type: the equality operands
  (`compiler/src/check/expr/operator.rs`), an argument of a
  parameter with no inferred type parameter
  (`compiler/src/check/expr/call.rs`,
  `compiler/src/check/expr/multi_argument.rs`), an annotated binding
  (`compiler/src/check/stmt.rs`), and a store to a field or a
  declared binding (`compiler/src/check/expr/assign.rs`). The check
  (`compiler/src/check/staying.rs`) accepts a marked read; each other
  read keeps S011.
- Rule 1a: an equality operand that has the fact of §378 rule 8
  gives no fact of §219.1 rule 4 to the other operand
  (`compiler/src/check/narrowing.rs`).
- The S011 message is in sentences of at most 25 words and names the
  uses of rule 1.

Measured.

| Item | Result |
|---|---|
| `a541` at the contract pin | S011 at each of 10 reads |
| `a541` now: interpreter, development tier, ship tier, `node` | Equal, 10 lines, each checked by hand |
| `compiler/tests/never_read_at_a_declared_type.rs`: 74 programs | `tsc`: 50 accept, 4 TS2339, 20 TS18047; the checker accepts the 50 with rule 1 or its control, and rejects the others |
| 1,331 `.ts` files under `corpus/` and `examples/` against the pin | `a541` accepted; the other differences are the text of S011 |

The rounds ran on codex. The first round stopped at once: acceptance
item 2 asked for the conditional row that rule 2 rejects. The
contract moved that row to §395.3.

Phase Review (a subagent with no context): no CRITICAL, 1 MAJOR, 5
MINOR, each fixed.

- MAJOR, fixed (rule 1a). After `h.a === o` was accepted, the
  equality narrowing read the type `A` of `h.a` and narrowed
  `o: A | null` to `A`, so `if (h.a === o) { return o.x; }` and 6
  more forms were accepted; `tsc` gives TS18047. The run was
  correct.
- MINOR, fixed (rule 1b). A store to an element was a use of rule 1;
  the element has no null fact, so a copy of the element and its
  member read were accepted, and `tsc` gives TS2339.
- MINOR, fixed: `r610` did not cite C7; the message of S011 had a
  sentence of 50 words; the witness of the site kept a function
  that it did not call; a test column was a record that no check
  read.
- The fixes have no second review.

`tools/gate.sh full` on the tree before this record:

```text
gate full f0437e08aaeed6cea42784e299ceaa04b0e8774a dirty:31 debug 4543/0/10 release 4520/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 395.6 Open

1. The item of §395.3.
2. A store to an element stays S011 (rule 1b). `tsc` accepts the
   store.
