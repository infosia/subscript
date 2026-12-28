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
   emitted C is byte-equal. One form is the exception: a spread
   of a `null[]` into an array of a nullable function type gets
   the conversion of rule 7.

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
