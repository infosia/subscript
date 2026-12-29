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
   `for…of` subject, a spread source, the source of
   `Array.from` and of `new Set`, the message of `new Error`,
   and the data of a file write take an alias, plain or
   wire-mapped, with the result of its member text.
2. **An alias and a string join to a string.** The operands
   are the two arms of a conditional, the two operands of `??`,
   and the elements of an array literal with no context type.
   Each operand has one of the types `A`, `A | null`, `string`,
   `string | null`, and `null`; one operand at least is an
   alias and one at least is a string. The join is `string` if
   no operand can be null, and `string | null` if one can. One
   function decides the join for each consumer. Two aliases,
   and an alias with a literal of one of its members, keep the
   alias as today.
3. **`A | null` is a `string | null` where one is read.** A
   place of type `string | null` takes a value of type
   `A | null`: the absence stays the absence, and a member
   gives its text. The conversion is one test of the
   discriminant and one read of the member table; it allocates
   nothing.
4. **`===`, `!==`, `==`, and `!=` compare an alias operand
   with a string operand** for each pair of `A`, `A | null`,
   `string`, and `string | null` that has an alias on one side
   and a string on the other. A string literal that is not a
   member of the alias is S100, as `tsc` gives TS2367.
5. A position that rejects a `string` rejects an alias with
   the same code.

### 437.2 Not in this section

- `A[]` where a `string[]` is expected, and `() => A` where a
  `() => string` is expected. The element and the result have
  another representation: a conversion copies each element and
  ends the sharing of the array (core principle 16). `tsc`
  accepts each (collision C7 gets the row in this section).
  The same holds for `(A | null)[]`, `Map<string, A>`,
  `Promise<A>`, and each other type that holds an alias.
- A relational operator and an index on a `string`: S100 for a
  `string` too.
- A joined value is a `string`: it does not keep the members.
  `(h?.k ?? "none") === "typo"` and
  `const z = b ? a : "zz"; z === "typo"` are accepted, and
  `tsc` gives TS2367. The checker has no union of literals for
  a `string` either: `const z = b ? "x" : "zz"; z === "typo"`
  is accepted at the pin (backlog item 90).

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

### 437.4 The form

- `convert_string_operand` (`check/string_operand.rs`) builds
  the one conversion, the HIR `Cast` that existed for `A` to
  `string`. A place of type `string` or `string | null` calls
  it from `place_value` (`check/type_rules.rs`); the readers
  of rule 1 call it at their site. The lowering evaluates the
  operand one time, tests the discriminant, and reads the
  member table. No HIR or LIR record, no LIR instruction, and
  no runtime function is new.
- `conditional_join` decides the type of rule 2 for each
  consumer. `join_value_operands` converts the two operands
  and returns them with the type, for the conditional and for
  the three paths of `??`. An array literal converts each
  earlier element in a loop of its own.
- The value of an assignment expression has the type of the
  converted right side.
- The first conversion of a member in a Context interns its
  text: one allocation for each member. 100,000 more
  conversions allocate nothing (ship tier, plain and
  wire-mapped).

### 437.5 Open

Each item is at the pin too, apart from item 1.

1. The value of `(p = n1())` with `p: string | null` has the
   type `string | null`; `tsc` gives the type of the right
   side. `const y: A | null = (p = n1());` is S100. The pin
   rejects the assignment. Rare.
2. An alias with `string | undefined`: `b ? u() : a` and
   `n0() ?? u() ?? s` are S100; a `string` in the place of the
   alias runs (backlog item 89).
3. `===` does not narrow `A | null`: `if (p === t) return p;`
   with a result `string` is S100 (item 89).
4. `v === s` for an optional parameter `v?: A` is S100
   (item 89).
5. `[a, ...zs, s]`: an array literal with a spread after an
   alias element does not join. Contrived.
6. `f(sn())` for `f(v?: string)` is S012, and `f(pn())` is
   S100: the codes of rule 5 differ.
7. The "= subscript:" alternative is shown for `A[]` to
   `string[]` and for `() => A` to `() => string`, and not for
   `() => A | null`, `(A | null)[]`, and `Promise<A | null>`.
8. `[s, sn()]` and `[s, null]` with no context type are S100
   for a `string`, and `[a, sn()]` is accepted (item 89).
9. `Map<string, A>.get` is S014: `A | undefined` has no form
   (§407.5).
10. `r705` and `r706` have the verdict of the pin; `r707` is
    Red at the tree of round 2 only.

### 437.6 Phase Review

Five rounds of the coding agent and two reviews.

- Review 1, of rounds 1 to 2: CRITICAL 1, MAJOR 4, MINOR 11;
  238 programs in the dev and ship tiers against `node`,
  `tsc`, and the pin.
  - CRITICAL: an assignment used as a value kept the alias
    type after its right side converted. The dev tier stopped
    with an internal error, and the ship tier printed a wrong
    value. `p = q = a` for a plain alias stopped at the pin
    too.
  - MAJOR 1, 2: `e?.o ?? "none"` for a member of type
    `A | null` and of type `A`. The three findings have one
    class: a node took its type apart from the operand that
    the checker converts. Round 3 reads the type from the
    converted operand.
  - MAJOR 3: `p === "typo"` for `p: A | null` was accepted;
    `tsc` gives TS2367. Round 2 made it.
  - MAJOR 4: rule 2 named `A` with `string` only. The rule
    above has the full set of operands.
  - `==` and `!=`, a second diagnostic for
    `const z: A = b ? a : s;`, a test that ran three entries
    in the three tiers a second time, and four absent axes of
    the parity test: round 3. The other MINOR findings are
    §437.5 items 2 to 7.
- Review 2, of round 3: CRITICAL 0, MAJOR 0, MINOR 7; about
  350 programs, each as a plain alias, a wire-mapped alias,
  and a `string`, on the three builds, `node`, `tsc`, and the
  ship tier. No wrong value, no internal error, and no
  difference of the dev and ship tiers. The class of the
  CRITICAL finding was not found in `??=`, `+=`, a `return`,
  a `for` header, `yield`, and `await`.
  - Two test findings (no literal row for `==`; a cross test
    that ran a form eight times and passed with no control):
    round 4, three test files.
  - The others are §437.2 and §437.5 items 2, 7, 10.

No review read round 4. The interpreter ran the corpus entries
and the parity test only.

The planner's handoff of round 3 said that the value of an
assignment has the type of the place. `tsc` gives the type of
the right side (§437.5 item 1).

Gate, on the tree of round 4: `gate full 0a61481c… dirty:52 debug 4817/0/10 release 4794/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0`. The Linux and Windows gates did not run.

`check` and `run` of the 1,499 files of `corpus/` and
`examples/` equal the pin apart from `a604` to `a609`, and the
diagnostic text of `r501`; the emitted C of each accept entry
that the pin accepts is byte-equal (round 3). The parity test
costs 2.0 s for the cross of six consumers and 0.5 s for the
other places.
