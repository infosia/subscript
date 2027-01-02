<!-- §459 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 459. A search on elements with the `undefined` spelling

*(Added 2027-01-02.)* Origin: §458.3 item 1; backlog item 111.

Problem, measured at `fc3c27eb` with the release CLI, `tsc`, and
`node`. `g(n)` has the result `A | undefined`.

| Form | `fc3c27eb` | `tsc` | `node` |
|---|---|---|---|
| `m.get("a")` on a `Map<string, A \| undefined>` | S014 | accepts | runs |
| `xs.find(f)` and `xs.findLast(f)` on an `(A \| undefined)[]` | S014 | accepts | runs |
| the same on `string \| undefined` and on a `@ValueType` class `V \| undefined` | S014 | accepts | runs |
| `first<T>(xs: T[]): T \| undefined` with `xs.find`, for `T = A \| undefined` | S014 | accepts | runs |
| `xs.pop()`, `xs.shift()`, `xs.at(-1)`, `m.getOr(k, d)` on the same types, array not empty | accepts, equal to `node` | accepts | runs |
| `q.shift()` and `q.pop()` on an empty `(A \| undefined)[]` | accepts, traps (`empty-pop`) | accepts | `undefined` |

The text of the S014 says that the result needs both `null` and
`undefined` (§195.5 rule 3). That is true for a `null` element.
For an element with the `undefined` spelling the lib result is
`A | undefined | undefined`, which is `A | undefined`. JavaScript
gives `undefined` for a miss and for a stored absence, so one
state is the correct result.

### 459.1 Rules

1. **The result is the element type.** `Map.get` on a map whose
   value type has the `undefined` spelling at its top level has
   the value type as its result. `find` and `findLast` on an
   array whose element type has that spelling have the element
   type as their result. No new representation: the result of a
   miss and a stored absence are the same value, as `pop` on an
   array with elements gives at the pin.
1a. **`pop()` and `shift()` on an empty array give the
   absence.** If the element type is `X | undefined` and it
   owns no counted value (§171), the two calls do not trap on
   an empty array. They give `undefined`. This includes a
   `@ValueType` class `V | undefined`: the element is a
   nullable box, and `Map.get` and `find` give its absence by
   rule 1. §196.1 rule 2 kept the trap for each nullable
   element; its reason holds for the `null` spelling (two
   spellings) and for a counted owner, and both keep the trap.
   `V[]` and a scalar array have no absence and keep the trap.
   The reason does not hold here: a drain loop
   `while ((x = q.shift()) !== undefined)` traps at the pin,
   and `node` ends it. §196.1 rules 4 and 5 hold: a discarded
   call keeps its release, and a non-empty array has no added
   cost.
1b. **The call carries the decision.** The checker decides,
   for each `pop()` and `shift()` call, if an empty array gives
   the absence or the trap (§196.1 rules 1 and 2, rule 1a). The
   call carries that decision through the HIR and the LIR, and
   each tier reads it. A tier does not derive it from the
   element type and the result type: the `undefined` spelling
   is not in the types that the tiers read. At the pin the
   tiers derive it from the two types, and for rule 1a the two
   types are equal to those of the `null` twin.
   The LIR verifier checks the decision against the types where
   the types decide: a call with a non-nullable element and a
   nullable result has the decision of the absence, a call with
   the decision of the absence has a nullable result, and only
   `pop` and `shift` carry that decision.
2. **Each builtin with a declared result `X | undefined`
   follows rule 1.** The table of §195.5 rule 2 is the list. A
   member of the table that is rejected on an element with the
   `undefined` spelling, with the reason of §195.5 rule 3, is
   accepted. The coding agent lists each member of the table
   with its verdict at the pin and after the change.
3. **A generic instance follows rule 1.** The result
   `T | undefined` of a search on `T[]` or on `Map<K, T>` is
   the binding, if the binding has the `undefined` spelling
   (§457.1 rule 1).
4. **The `null` spelling stays S014** (§195.5 rule 3): the
   result needs two spellings. The diagnostic shows one more
   correction: the `undefined` spelling of the element type.
   It shows that correction only if the corrected type is
   legal. A string-literal alias `S | null` has no `undefined`
   twin (§458.1 rule 3), so its diagnostic keeps the text of the
   pin. The text and the `= subscript:` block show the same
   correction.
5. **Each other rule stays.** `i32 | undefined` is S011. A
   search on an array of a `@ValueType` class `V[]` keeps its
   verdict. A `Map` as the subject of `for…of` and a held
   `values()` view keep their S014.
6. **No accepted program of the pin changes,** with one
   exception: a program of rule 1a that trapped at the pin.
   The emitted C of each accept entry is equal to the pin.

### 459.2 Acceptance

- Accept entry `a647-search-undefined-element`, `js-comparable`.
  It has `Map.get`, `find`, and `findLast` on a class, a
  `string`, and a `@ValueType` class with the spelling; a hit,
  a miss, and a stored absence for each; a narrowed use of the
  result, `?.`, and `??`; the generic forms of rule 3. Each
  line of the golden comes from a value that the program
  computes.
- `a647` also has rule 1a: a drain loop with `shift`, and a
  `pop` on an empty array, for a class and a `string`.
- `r435` stays S014; its text has the correction of rule 4.
  `r691` and `r692` (a string-literal alias) keep the text of
  the pin.
- Unit tests: rule 1 for each member with the `null` twin as
  the rejected control; rule 3; rule 4 text; the table of rule
  2 against the declared results.
- The three tiers give the golden of `a647`.
- Each new accept of a matrix (member × element type × use)
  checks with `tsc` and is equal to `node`.

### 459.3 Open

1. An inferred type predicate. For a lambda with no result
   annotation, `tsc` reads `(x) => x === undefined`, `(x) => !x`,
   and a literal test `(x) => x === "b"` as a type guard, and
   the result of `find` has the narrowed type. This compiler
   gives the element type. It accepts a member read of a result
   that is always absent, an assignment to the `let` that holds
   it, and a comparison with another literal; `tsc` gives
   TS2339, TS2322, and TS2367. The literal form is equal at the
   pin on a `string[]`. With the annotation `: boolean` the two
   agree. Contrived.
2. A callback that shortens the array in `find`: JavaScript
   visits the removed index as `undefined`, and this compiler
   stops at the new length. The pin is equal on `A[]`.
   Contrived.
3. `xs.at(i)` out of range traps on each element type. `node`
   gives `undefined`. The pin is equal. `at` has the declared
   result `T` in the prelude.
4. `find` and `findLast` on a function-typed element are S014 by
   the element-kind rule (Q22), with and without the spelling.
5. The correction of rule 4 is legal for the element type and
   can be illegal at the declaration: a field
   `(A | null)[]` of a class that `JSON.parse` reads, and a
   descriptor member. The corrected form is S012 there
   (§458.1 rules 3 and 4a). The message also names `findIndex`,
   which checks.
6. `pop()` and `shift()` on an empty `(A | null)[]` trap, and
   `node` gives `undefined`. The result needs two spellings
   (rule 1a). The `undefined` spelling of the element is the
   correction; no diagnostic shows it, because the call is
   accepted.
7. The tiers cannot check the decision of rule 1b for an
   element `X | undefined` against the types: the `null` twin
   has the same types. The unit tests of the checker and the
   three-tier tests hold it.

### 459.4 Amended sections

- §195.5 rule 3: an element with the `undefined` spelling is
  legal (rule 1).
- §196.1 rule 2: a nullable element with the `undefined`
  spelling and no counted value gives the absence (rule 1a).
  The tiers read the decision from the call (rule 1b).
- `stdlib.md` §9.4, §9.10, §10; `collisions.md` C22 and the
  `shift` note.

### 459.5 Phase Review

*(Added 2027-01-02.)* Five rounds and two reviews, each review
by a fresh reviewer on the tree against `2424a4f9`.

- Round 1 stopped at its stop condition: the first `a647` had
  the form of open item 1, and `tsc` rejects it. Round 2 gave
  each predicate of `a647` its annotations. The checker change
  is in three files; no tier changed.
- Review 1, on the tree of round 2: CRITICAL 0, MAJOR 2, MINOR
  6. About 108 programs; each new accept equal to `node`, 48
  equal on the ship tier. MAJOR 1: the new correction was false
  for a string-literal alias. MAJOR 2: `shift()` on an empty
  `(A | undefined)[]` traps, equal at the pin; the contract
  said that `pop` was equal to `node`, measured on an array
  with elements only. Rule 1a is the result.
- Round 3 stopped twice. The first stop was the handoff of the
  orchestrator: it kept the stop condition of round 1 for a
  case that was decided. The second stop was a fact that the
  form did not carry: the `undefined` spelling is erased before
  the tiers, and the tiers derived the empty result from two
  types that are equal for the two spellings. Rule 1b is the
  result.
- Round 4: the checker decides, and the call carries
  `EmptyRemoval` through the HIR and the LIR; six consumers
  read it; the helper that derived it is gone. The LIR text
  prints the decision of the absence only, and the snapshot
  moves no line.
- Review 2, on the tree of round 4: CRITICAL 0, MAJOR 1, MINOR
  9. No wrong output and no wrong trap against the contract;
  the decision is per generic instance (one body, `A |
  undefined` gives the absence and `A | null` traps, in both
  orders, on two tiers). 599 of 600 accept entries emit the C
  of the pin; the other is `a647`. MAJOR: `(V | undefined)[]`
  of a value class kept the trap, as the contract of round 4
  said, with no reason that holds for a nullable box. Rule 1a
  now has each element with no counted value.
- Round 5: the value class; the verifier checks both
  directions, with a test that builds each violating call; the
  trap of the `null` twin and the two instances of one generic
  body have tests; a corpus pass of about 10 s is gone. No
  review ran on the tree of round 5: the probes of the
  orchestrator and the table of the coding agent cover the
  value class rows.
- The table of empty removals after round 5 (7 element types ×
  3 spellings × 2 members, three tiers): 12 rows change from
  the trap to the absence, each equal to `node`; each other row
  is equal to the pin.
- The matrix of searches (324 programs): 93 new accepts, each
  accepted by `tsc` and equal to `node`.
- The corpus after round 5: 1,337 entries with the verdict, the
  output, and the emitted C of the pin; the text of one reject
  entry changes (`r435`).
- 200,000 pushes with a discarded removal (review 2, dev tier):
  0.023 s and 33.5 MB for `A | undefined`, `A`, and `A | null`;
  the pin is equal.
- Gates, each on the tree of its round alone:
  round 2 `gate full 2424a4f942e414f701b5d7b137b8116569f75dcf dirty:11 debug 4982/0/10 release 4959/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`;
  round 4 `gate full 2424a4f942e414f701b5d7b137b8116569f75dcf dirty:88 debug 4985/0/10 release 4962/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`;
  round 5 `gate full 2424a4f942e414f701b5d7b137b8116569f75dcf dirty:90 debug 4988/0/10 release 4965/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
- Not measured: the interpreter as a separate run by a
  reviewer, a hot reload that changes the spelling of an
  element, the emitted C of the 80 entries that need a host
  header (review 2), a Worker, the Linux and Windows hosts.
