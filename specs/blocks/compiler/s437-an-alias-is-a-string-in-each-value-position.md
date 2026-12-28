<!-- §437 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 437. An alias is a string in each value position

*(Added 2026-12-29.)* Origin: backlog item 87; the reviews of
§431 and §435.

Problem, measured at `ef94b8e3` in the dev tier, with
`type A = "x" | "y";`, `a: A`, `pn(): A | null`, `s: string`.
`tsc` accepts each program and `node` runs it. The same
position accepts a `string` or a `string | null` today.

| Program | subscript |
|---|---|
| `for (const c of a) …`, `[...a]` | S014 |
| `new Error(a)` | S100 "the `Error` message must be a `string`, got `A`" |
| `const t = b ? a : s;` | S100 "conditional branches have no common type" |
| `const u = pn() ?? "zz";` (`"zz"` is no member) | S100 "the right operand expects `A`, got `string`" |
| `on(pn())` for `on(s: string \| null)`; the same for an initializer, a result, `push`, `Map.set`, an array element, a conditional arm | S100 "expects `string \| null`, got `A \| null`" |
| `pn() === s` | S100 "operator `===` not defined for `A \| null` and `string`" |

47 forms were measured. The others run with the output of
`node`, or have the rejection that a `string` has in the same
position (`a < "y"`, `a[0]`, `` `${pn()}` ``, `"q" + pn()`).

### 437.1 Rules

1. **An alias value is a string where a string is read.** A
   `for…of` subject, a spread source, and the message of
   `new Error` take an alias, plain or wire-mapped, with the
   result of its member text.
2. **An alias and a string join to a string.** The two arms of
   a conditional, and the two operands of `??`, with the types
   `A` and `string` (in each order, and `A | null` with
   `string` for `??`) have the type `string`. Two aliases, and
   an alias with a literal of one of its members, keep the
   alias as today.
3. **`A | null` is a `string | null` where one is read.** A
   place of type `string | null` takes a value of type
   `A | null`: the absence stays the absence, and a member
   gives its text. The conversion is one test of the
   discriminant and one read of the member table; it allocates
   nothing.
4. **`===` and `!==` compare an alias operand with a string
   operand** for each pair of `A`, `A | null`, `string`, and
   `string | null` that has an alias on one side and a string
   on the other.
5. A position that rejects a `string` rejects an alias with
   the same code.

### 437.2 Not in this section

- `A[]` where a `string[]` is expected, and `() => A` where a
  `() => string` is expected. The element and the result have
  another representation: a conversion copies each element and
  ends the sharing of the array (core principle 16). `tsc`
  accepts each (collision C7 gets the row in this section).
- A relational operator and an index on a `string`: S100 for a
  `string` too.

### 437.3 Acceptance

1. Accept entries, `js-comparable`, in the three tiers, Red at
   the pin: each row of the table, for a plain and a
   wire-mapped alias; rule 3 in each place of the row; rule 4
   in each pair and each order.
2. A parity test with its axes derived where the checker has a
   table: for each place kind that takes a `string | null`
   (argument, initializer, assignment, result, array element,
   field, conditional arm), a `string | null` value and an
   `A | null` value of the same text give the same verdict and
   output; for rule 5, each position that rejects a `string`
   rejects an alias with the same code. The cost is stated and
   measured.
3. Reject entries for the two forms of §437.2, each with the
   measured `tsc` verdict, and the "= subscript:" alternative
   (`xs.map((a: A): string => a)`).
4. `check` and `run` of each `.ts` of `corpus/` and `examples/`
   equal the pin; the emitted C of each accept entry is
   byte-equal.
5. `tools/gate.sh full`: exit 0.
