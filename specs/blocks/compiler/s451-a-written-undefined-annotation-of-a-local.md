<!-- §451 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 451. A written `T | undefined` annotation of a local

*(Added 2026-12-31.)* Origin: backlog item 111; §450.3 items 8
and 9. Owner decision of 2026-12-31: §195.1 rule 5 changes for
a local.

Problem, measured at `bf08ccfc` with the release CLI, `tsc`, and
`node`. `gu` and `gv` give an `A | undefined`, `gn` gives an
`A | null`, and `mk` gives an `A`.

| Form | Here | `tsc` | `node` |
|---|---|---|---|
| `let a: A \| undefined = gv();` | S012 | accepts | runs |
| `const a: A \| undefined = m.get("k");` | S012 | accepts | runs |
| `let a: A \| undefined = undefined; a = mk();` | S012 | accepts | runs |
| `let a: A \| undefined; a = mk();` | S012 | accepts | runs |
| `let a: A \| undefined; print(a === undefined)` | S012 | accepts | `true` |
| `let s: string \| undefined = gs(); s = undefined;` | S012 | accepts | runs |
| `let a: A \| undefined = gn();` | S012 | TS2322 | |
| `let n: i32 \| undefined = undefined;` | S012 | accepts | runs |

An inferred local has the type already: `let a = gu();` checks,
takes `a = mk()` and `a = undefined` (§450), narrows, and is
captured. The written form of that type is rejected. The reason
of §195.1 rule 5 for a local was that the token had no value
position; §450 removed it.

The `null` twin of a form is the form with `null` in the place
of each `undefined`. Each twin of the first four rows and of
the sixth row runs at the pin. The twin of the fifth row is
S100 (a read before an assignment), as `tsc` gives TS2454 for
it.

### 451.1 Rules

1. **The position.** A `T | undefined` annotation is legal as
   the declared type of a `let` or `const` local. A local is a
   declaration inside a function, a method, a lambda, or a
   block of one, and the declaration of a `for` statement. A
   module variable is not a local (§195.1 rule 6).
2. **The set of `T`** is the set of §195.1 rule 4. A type
   parameter is in it, as in a result. A `T` outside the set
   gives the S011 of that rule: `let n: i32 | undefined` is
   S011.
3. **The type** is the type that an inferred local of a
   `T | undefined` value has. Each rule for that local
   applies: the assignment of §195.1 rule 7 and of §450, the
   facts of §450 rule 4, the tests of §447, and the capture
   rules.
4. **The initializer** converts as a returned value converts to
   a `T | undefined` result (§195.2): a `T` and a
   `T | undefined` are accepted. The `undefined` token is a
   value in this position; the declared type gives it its type
   (§450 rule 2). A `null` literal and a `T | null` value give
   the S012 of §195.8.
5. **No initializer.** A `let` local of this type with no
   initializer has the absence as its first value, as
   JavaScript gives it. Its HIR is the HIR of the declaration
   with the initializer `undefined`. A read before an
   assignment is legal and has the absent fact. This differs
   from the `null` twin, as `tsc` differs.
6. **The fact after the declaration** is the fact of the
   `null` twin: after `let a: A | undefined = mk();`, a read of
   `a.x` is legal. After an initializer that is the token, or
   after no initializer, the local has the absent fact.
7. **Each other position stays rejected** (S012, §195.1 rule
   5): a parameter, a field, a module variable, a type
   argument, a type alias, a function type, an arrow result,
   an `async` result, and a generator result.
   `T | null | undefined` stays S011. `let a: undefined` stays
   S012.
8. **The text.** The S012 text of the position names the local:
   "`T | undefined` is legal only as the result type of a
   function declaration or a class method, and as the type of
   a local". The texts of §450.3 item 8 name a correction that
   checks.
9. **The form.** The resolver permits the spelling for the
   annotation of a local as it permits it for a result. The
   declaration with no initializer lowers through the path of
   an initializer. No tier, LIR, or runtime change. A program
   that `check` accepts builds.
10. `docs/tutorial-typescript.md` states the rules of §450 and
   of this section in each sentence on `undefined` (§450.3
   item 9).

### 451.2 Acceptance

- The first six rows of the table run and equal `node`. Row
  seven is S012 with the text of §195.8. Row eight is S011.
- An accept entry, Red at the contract pin, `js-comparable`:
  a `let` and a `const` with an initializer from a function
  result, from `Map.get`, and from `find`; an initializer `T`
  with a read of a member; the token as the initializer; no
  initializer with a read before an assignment and with an
  assignment in a loop; a `string`, an array, a `Map`, and a
  function type; a type parameter in a generic method; a
  capture that writes the local; a `for` declaration; and an
  assignment of the token.
- `r428-undefined-local-annotation` is no longer a reject
  entry. The round removes it and each citation of it; its
  program is in the accept entry.
- Reject entries, each with what `tsc` does from a run: an
  initializer `gn()` (rule 4, S012); a read of `a.x` after
  `let a: A | undefined;` (rule 5, S011); a module variable
  `let g: A | undefined = undefined;` with a reference type
  (rule 7, S012). `r13`, `r429`, `r430`, and `r434` keep their
  codes.
- A twin test. The axes: `let` and `const`; the initializer
  (none, the token, a `T` value, a `T | undefined` value, a
  `T | null` value, the `null` literal, a `?:` with the token,
  a `??` with the token); the type (class, array, `Map`,
  `Set`, function type, `string`, a generic instance, a type
  parameter, `i32`); and the use after the declaration (a
  member read, an absence test with a member read, an
  assignment of a `T`, an assignment of the token, a capture
  that writes). For each cell the verdict equals the verdict
  of the `null` twin, apart from the cells of rule 4 and rule
  5; the test asserts the code of each such cell and names its
  rule. For each type the test asserts that the prelude with
  no action checks, and asserts the count of accepted cells.
  It has a control: a pair with different verdicts fails the
  comparison. The test states its count and its cost.
- A test of rule 7: each position, with the code and the text
  compared against the text in the test.
- A unit test of rule 5 with a control: `let a: A | undefined;`
  with a read of `a === undefined` checks, and the `null` twin
  is S100.
- `tsc` accepts each program that this section accepts, from a
  run of `tsc`.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entries and `r428`.
- The rejection tables, the witnesses, the rejection examples,
  the language reference, and the divergence table follow.
  §195.1 rule 5 and C7 cite this section.
- `tools/gate.sh full`: exit 0.

### 451.3 Not in this section

- A parameter, a field, and a module variable of the type.
  Each is storage or a call form (§195.1 rule 6, §416).
- A `T | undefined` with a `T` outside the set of §195.1
  rule 4.
