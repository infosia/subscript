<!-- §450 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 450. The `undefined` token as a value of a `T | undefined` type

*(Added 2026-12-31.)* Origin: backlog item 69; §416.5 item 3.

Problem, measured at `df33b004` with the release CLI, `tsc`, and
`node`. `gu` gives an `A | undefined`, `gn` gives an `A | null`,
and `mk` gives an `A`.

| Form | Here | `tsc` | `node` |
|---|---|---|---|
| `function f(a?: A) { … a = undefined; … }` | S012 | accepts | runs |
| `let a = gu(); a = mk(); a = undefined;` | S012 | accepts | runs |
| `while (cur !== undefined) { n += cur.x; cur = undefined; }` | S012 | accepts | runs |
| `const a = k > 0 ? undefined : gu();` | S012 | accepts | runs |
| `const a = gu() ?? undefined;` | S012 | accepts | runs |
| `let a = gn(); a = mk(); a = null;` | runs | accepts | same output |
| `const a = k > 0 ? null : gn();` | runs | accepts | same output |
| `const a = gn() ?? null;` | runs | accepts | same output |

1. **A `T | undefined` type has places since §195 rule 6 and
   §416**: a local with an inferred type, and an optional
   parameter of a reference type. A program can write a value to
   such a place and cannot write the absence.
2. **The representation exists.** `T | undefined` is the nullable
   pointer of `T | null` (§195.1 rule 1). The `null` token has
   each position of the table for a `T | null` type.
3. **§195.2 rule 2 gave the token three positions** when a
   `T | undefined` type was a function result only. That reason
   does not hold for a local and for a parameter.

The **`null` twin** of a program is the program with each
`undefined` token as `null`, each `T | undefined` type as
`T | null`, and each optional parameter `name?: T` as
`name: T | null`.

### 450.1 Rules

1. **The `undefined` token is a value in three more positions:**
   the right side of `=` (a chain `a = b = undefined` also), an
   operand of `?:`, and the right operand of `??`. Its type is
   the absence with the `undefined` spelling.
2. **The position accepts the token if the `null` twin accepts
   `null` there** and the other type has the `undefined`
   spelling: the type of the assigned place, the type of the
   other operand of `?:`, or the type of the left operand of
   `??`. The result type has the `undefined` spelling.
3. **The assigned place is a local or a parameter of §416 rule
   1**, written directly or through a capture. No other place
   has a `T | undefined` type (§195.1 rule 5).
4. **The statement gives the facts of the `null` twin.** After
   `a = undefined`, a read of `a.x` is S011, and
   `a === undefined` reads the place.
5. **The two spellings stay apart.** `undefined` at a place of
   type `T | null` or of type `T` is S100, a type mismatch that
   names the two types. `tsc` gives TS2322. A `?:` or a `??`
   that joins the token with a `T | null` value is S011, with
   the text of `r436`.
6. **Each other position keeps S012**: an initializer with no
   other operand (`let a = undefined;`), an argument at a
   required parameter (§412), an array element, an operand of an
   arithmetic operator, and each annotation of §195.1 rule 5. An
   optional parameter of a value type (§406) keeps
   `OptionalParameterUndefinedStore`: its presence is a part of
   the call.
7. **The S012 text of the token names the new positions.** The
   text ends with "as an argument at an optional parameter
   position, and as a value of a `T | undefined` type".
8. **No tier changes.** The HIR has the `null` literal (§195.7
   rule 2). The HIR of an accepted statement equals the HIR of
   its `null` twin.

### 450.2 Acceptance

- The five S012 rows of the table run and equal `node`.
- An accept entry, Red at the contract pin, `js-comparable`:
  `a = undefined` for an optional parameter of a class, of an
  array, and of a function type; for a local from a function
  result and from `Map.get`; for a `string | undefined` local;
  through a capture; in a loop that ends with the assignment;
  a chain; the `?:` forms with the token first and second; and
  `??` with the token.
- Reject entries, each with what `tsc` does from a run:
  `a = undefined` for an `A | null` local (rule 5, S100); a read
  of `a.x` after `a = undefined` (rule 4, S011);
  `k > 0 ? undefined : gn()` (rule 5, S011). `r13`, `r117`,
  `r422` to `r438`, and `r641` keep their codes.
- A twin test: for each position of rule 1, each place of rule
  3, and each of the types class, array, `Map`, function type,
  and `string`, the program and its `null` twin have the same
  verdict, and the accepted pair has the same HIR apart from the
  type spelling. The test states its count and its cost.
- A test of rule 6 with each diagnostic compared against the
  text in the test: `let a = undefined;`, `n = undefined` for
  `n?: i32`, an array element, and an argument at a required
  parameter.
- A unit test of rule 4 with a control: the read after
  `a = mk()` is accepted, and the read after `a = undefined` is
  S011.
- `tsc` accepts each program that this section accepts, from a
  run of `tsc`.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entries.
- The rejection tables, the witnesses, the rejection examples,
  the language reference, and the divergence table follow.
  §195.2 rule 2, §416 rule 7, and C7 cite this section.
- `tools/gate.sh full`: exit 0.

### 450.3 Not in this section

- `n = undefined` for an optional parameter of a value type.
- A written `T | undefined` annotation of a local, a field, a
  parameter, an array element, or a lambda result.
- `void 0`.
