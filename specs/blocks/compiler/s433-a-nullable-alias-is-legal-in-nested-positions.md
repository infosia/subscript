<!-- §433 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 433. A nullable alias is legal in the nested positions

*(Added 2026-12-28.)* Origin: backlog item 70; the measurement
`specs/tracking/m70-nested-nullable-alias.md`. Amends §407 rule
7 and §432 rule 1.

Problem, measured at `9ee1f177`, with `type A = "x" | "y";`.
`tsc` 5.9.2 accepts each form.

| Form | subscript |
|---|---|
| `const xs: (A \| null)[] = ["x", null];` | S011 |
| `const xs = [p, nn];` with `p`, `nn` of `A \| null` | S011 |
| `for (const q of [p, nn]) { … }` | runs, output of `node` |
| `new Box<A \| null>(p)`, `id<A \| null>(p)`, `id(p)` | S011 |
| `async function f(): Promise<A \| null>`, awaited | S011 |
| `function* g(): Generator<A \| null>` | S011 |
| `JSON.parse<(A \| null)[]>(s)` | S014 |
| `const xs: (string \| null)[] = ["x", null];` | runs |

The rejection is §407 rule 7. The measurement M70 removed it in
a prototype (78 lines out, 5 lines in, no change of the mapping
of §407 rule 10): no wrong value in 271 programs in the dev
tier, and in samples of the ship tier and the interpreter; the
emitted C of programs that HEAD accepts is byte-equal; an
element is an `int32_t`. The rejection has no reason in the
representation, and it is not regular: the same type is legal
or not by whether a binding holds it.

### 433.1 Rules

1. **`A | null` is legal in each position where `string | null`
   is legal**, for a plain and a wire-mapped alias: an array
   element (each depth), a `FixedArray` element, a type
   argument that is explicit or inferred, a `Map` value, the
   result of an async function and of a generator, and a
   binding of an inferred type. The value is the discriminant of
   the alias with the reserved value for the absence (§407 rule
   9); a container adds no storage to it.
2. **Two positions stay rejected**, with their texts: a field of
   a `@ValueType` class and a boundary position (§407 rule 8;
   owner decision of 2026-12-28 for the field). A C reader does
   not know the reserved discriminant.
3. **An operation follows `string | null`.** An operation that
   is rejected for a `string | null` element or value is
   rejected for `A | null` with the same code and the same
   reason: `find` and `findLast` on a nullable element, `get`
   on a nullable `Map` value, `join` on nullable elements,
   `splice` with inserted elements, a nullable `Map` key and
   `Set` element (S014, a key kind), a template operand with no
   narrowing. An operation that runs for `string | null` runs
   for `A | null`, with the output of `node`.
4. **JSON follows rule 1.** A nested `A | null` is a JSON type
   in each position where a nested `string | null` is one (an
   array element, a `FixedArray` element, a type argument of a
   generic class). A field of a `@ValueType` class stays out
   (rule 2). §432 rule 1 has this amendment.
5. **The two total checks stay** (§407 rule 10, §431 rule 4). A
   `null` that reaches a nested alias place takes the reserved
   discriminant of the alias of that place: an element store, a
   `push`, a `fill`, an array literal element, a `Map.set`
   value, a `return` in an async function, a `yield`, a type
   argument instance.
6. **A program that HEAD accepts keeps its result**, and its
   emitted C is byte-equal. Two forms are the exception. A
   spread of a `null[]` into an array of a nullable function
   type gets the conversion of rule 7. An async function that
   returns a promise with no `await`, with a nullable result
   type, stores a `null` as the placeholder of its result; its
   output does not change.

7. **An element copy converts the absence.** A form that copies
   elements from one container into another states the element
   type of its source and of its result: a spread element of an
   array literal, `Array.from`, and each other form where the
   two element types can differ. Where the two types have
   different representations of the absence, the form converts
   each element: a `null` of the source becomes the reserved
   discriminant of the alias of the result.
   `const row: (A | null)[] = ["y", ...[null, null]];` holds
   two absences. The total check before the erasure and the LIR
   verifier each compare the two element types of each copy
   form that the checker accepts with two different element
   types; neither skips a spread. A form that requires
   identical container types (`concat`, `splice`) has no
   comparison.

### 433.2 Not in this section

- `Enum | null`; `find` on `A[]` (an `A | undefined` result).
- A result form for `find` and `get` on a nullable element.
- A formatter for `join` on nullable elements.

### 433.3 Acceptance

1. Accept entries, `js-comparable`, in the three tiers, Red at
   the pin `b51b8f89` (S011 or S014): each position of rule 1
   with each source of the type (an annotation, an explicit
   type argument, inference with and with no binding), for a
   plain and a wire-mapped alias; stores of a member and of
   `null` by each form of rule 5; reads by `=== null`, a
   narrowing `if`, `??`, and a `switch` with `case null`; the
   array operations that run for `string | null`; `Map`
   `set`/`getOr`/`has`/`delete`/`values`; an async result
   awaited and a generator iterated; JSON `stringify` and
   `parse` of the nested forms with a round trip.
2. A parity test for rule 3, with its axes derived: for each
   method in the method tables of the checker for an array, a
   `FixedArray`, and a `Map` (read from the tables, not from a
   list in the test), one
   program with a `string | null` element or value and one with
   `A | null`: the verdict and the code are equal; where the
   two run, the outputs are equal after the member text. A
   method with no program states why. The test names the
   methods that `string | null` rejects, and each other method
   is accepted. The cost is stated and
   measured.
3. Reject entries for rule 2 (controls, not Red) and for three
   operations of rule 3 with an alias element (`find`, `get`,
   `join`): the code and the reason of the `string | null`
   form.
4. The reject entries that pin the removed rejection (`r648`,
   `r649`, `r686` to `r690`, and each other one the round
   finds) become accept entries or are deleted, and each
   deletion is reported with its reason.
5. `check` and `run` of each other `.ts` of `corpus/` and
   `examples/` equal the pin; the emitted C of each existing
   accept entry is byte-equal.
6. `tools/gate.sh full`: exit 0.
7. An accept entry for rule 7, `js-comparable`, in the three
   tiers, for a plain alias and for a wire-mapped alias with no
   member at 0: each copy form with a source of `null`
   elements, read through an exhaustive `switch`. A test builds
   the LIR that spreads a pointer element into a discriminant
   element, and the verifier names it.

### 433.4 The form

- The rejection of §407 rule 7 is out of the checker
  (`compiler/src/check/nullable_alias.rs`,
  `check/expr/type_arguments.rs`, `check/instance_chain.rs`),
  and the nested rejection is out of `json_serializable`. The
  mapping of §407 rule 10 has no change for a nested place.
- Rule 7: a spread and `Array.from` use one conversion loop in
  the lowering. It evaluates the source one time and stores the
  absence of the result element type: the reserved discriminant
  of an alias, the pair of a function type, the box form of a
  value class. The check before the erasure does not skip a
  spread and uses the `representation` function of §431. The
  LIR verifier compares the element type of a spread operand
  with the element type of the result.
- The placeholder of a result after an adopted promise is the
  absence of the result type where the type has one
  (`compiler/src/check/async_return.rs`), so the check of §429
  rule 3 holds with no exception.
- The parity test reads the method tables of the checker
  (29 array methods, 8 `FixedArray` methods, 10 `Map`
  operations): 150 checker calls in 0.104 s, 47 interpreter
  comparisons in 0.261 s.

### 433.5 Open

1. A spread reads its source after the later elements are
   evaluated: `const r = [...n, f(), ...n]` where `f` pushes
   to `n` gives a length of 5; `node` gives 4. The pin has the
   same result, for each element type with no conversion
   (backlog item 86).
2. The check before the erasure accepts a copy when the form
   carries the conversion flag, which the mapping sets. The
   independent comparison is the one of the LIR verifier.
3. The `representation` function gives one class to each array
   type. A copy between two nested arrays with different
   element representations is not reachable: the checker
   requires identical container types there.
4. No interpreter run of review-generated programs; no worker,
   mirror host, or hot reload program.
5. Files near the limit: `compiler/src/check/type_rules.rs`
   1,866 lines, `check/rejection_witness_index.rs` 1,860,
   `check/json.rs` 1,797, `compiler/tests/corpus_reject.rs`
   1,794.

### 433.6 Phase Review

Three rounds of the coding agent and three reviews.

- Review 1 (round 1: the rejections out, no other change):
  CRITICAL 1, MAJOR 0, MINOR 6. The CRITICAL, realistic:
  `["y", ...[null, null]]` into `(A | null)[]` stored the first
  member for each absence, and `Array.from<A | null>(n)` did
  the same; the three tiers agreed, so the gate of round 1
  passed. 1,440 other programs equal `node`. The measurement
  M70 and the matrix of round 1 held no spread of a `null[]`.
  Rule 7 and acceptance 7 are the answer: the form states both
  element types.
- Review 2 (round 2): CRITICAL 0, MAJOR 1, MINOR 7. 10,484
  programs against `node` and `tsc`: no wrong value of an
  alias; each conversion with no `null`-typed expression
  (`() => null` to `() => A | null`, `Promise<null>`,
  `Generator<null>`, `Box<null>`, `null[]` in each position) is
  rejected; 190 programs in the ship tier equal `node`. The
  MAJOR, realistic: `return load();` in an async function with
  the result `A | null` gave the internal diagnostic of §429
  rule 3 (33 programs, one site). The review found item 1 of
  §433.5 at the pin.
- Review 3 (round 3, the placeholder only): CRITICAL 0,
  MAJOR 0, MINOR 2. 564 programs with an adopted return over 25
  result types: each accepted one equals `node`, and the 510
  that the tree of round 2 accepts keep their output; 230 in
  the ship tier. The emitted C changes for the nullable
  reference result types only (rule 6 has the exception). The
  second MINOR is backlog item 84, which the pin has.

Gate, on the tree of round 3: `gate full ba371a1a… dirty:85
debug 4786/0/10 release 4763/0/10 skips 2/0 clippy 5/10/12
goldens-moved 1 exit 0`. The golden that moved is the LIR
snapshot (the async and generator entries). The gates of round
1 and round 2 passed too and did not see the findings of
reviews 1 and 2. After the gate, rule 6 got its second
exception and this record; no code changed. The Linux and
Windows gates did not run.

Red at the pin `b51b8f89`: `a581` to `a597` (S011 or S014).
`a595` and `a596` are Red at the tree of round 2 too. `r691` to
`r693` have the code of the `string | null` form (S014). `r648`,
`r649`, and `r686` to `r690` moved to `a581` to `a587`. The
headers of `a54`, `a61`, and `a272` are `js-comparable` with
the `Map.getOr` shim of the `node` runner.

Existing files: `check` and `run` of 1,445 programs equal the
pin; the emitted C of 568 accept entries is byte-equal.

Corrections to the handoffs: the pin CLI of round 1 was the
build of the M70 prototype, so the round reported no Red; the
planner measured Red against the build of the pin. The handoff
of round 3 stated that no `Map` method rejects a nullable
value; `Map.get` does (S014), and the coding agent measured it.
