<!-- §434 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 434. A spread reads its source at its position

*(Added 2026-12-29.)* Origin: backlog item 86; the second Phase
Review of §433.

Problem, measured at `6ace9bca` in the dev tier, with `node`
24. `tsc` accepts each program. No diagnostic.

| Program | subscript | `node` |
|---|---|---|
| `n = [1]`; `f` pushes 9 to `n` and returns 2; `[...n, f(), ...n]` | `1,9,2,1,9` | `1,2,1,9` |
| `m = [1, 2]`; `g` sets `m[0] = 50` and returns 3; `[...m, g()]` | `50,2,3` | `1,2,3` |
| `k = [1, 2, 3]`; `h` pops two elements and returns 4; `[...k, h()]` | `1,4` | `1,2,3,4` |
| `s = ["a"]`; `sf` pushes `"z"` and returns `"b"`; `[...s, sf(), ...s]` | `a,z,b,a,z` | `a,b,a,z` |
| `q = [1]`; `qf` pushes 5 to `q` and returns `q`; `[...q, ...qf()]` | `1,5,1,5` | `1,1,5` |

The operands of the literal are evaluated in source order (the
output of `[tag("t1", 1), ...mk("m1"), tag("t2", 2)]` shows it).
The elements of a spread source are read after the last
operand. A source of a `FixedArray` is right, because the
operand is a copy. The neighbour forms are right, measured: a
binary operand, a call argument, a compound assignment to a
local, a field, and an element, a template operand, `concat`,
`slice`, and a `Map` read, each with a later operand that
writes.

### 434.1 Rules

1. **A spread reads its source at its position.** The elements
   that a spread gives are the elements that its source holds
   when the evaluation reaches the spread, after each earlier
   element of the literal and before each later one. This holds
   for each element type and for `Array.from`.
2. **A literal with no later writer has no added cost.** When no
   element after a spread can write (each later element is a
   literal, a read of a local or a parameter, a read of a field
   that is not an accessor, an operator on these, or a spread
   of one of these), the lowering reads the source one time at
   the end, as it does today, and the emitted C does not
   change.
3. **A later element that can write** (a call, an assignment,
   an `await`, a `yield`, an accessor read, `new`) makes the
   lowering read the spread at its position. The cost is in the
   source: the literal shows the later element. A source whose
   elements need no conversion is copied in one bulk step, not
   by a loop over its elements. The time and the allocation
   count of the form are measured beside the pin (acceptance
   4).
4. **One classification.** The decision of rule 2 is one
   function over the HIR expression, with no default arm for an
   expression kind. An expression kind that the function does
   not name can write.

### 434.2 Acceptance

1. An accept entry, `js-comparable`, in the three tiers, Red at
   the pin (the output differs): the five programs of the
   table; a class element type, a `string | null` element, an
   `A | null` element with a `null[]` source, a function
   element; a later `await`, a later call that steps a
   generator (a `yield` is not a legal array element), a later
   `new` whose constructor writes, a later accessor read that writes;
   a nested literal; a literal as an argument and as a result;
   `Array.from`.
2. A unit test of the function of rule 4: each expression kind
   has a row.
3. `check` and `run` of each `.ts` of `corpus/` and `examples/`
   equal the pin. The emitted C of each accept entry with no
   later writer after a spread is byte-equal; the report names
   each other entry.
4. Cost, measured in the ship tier, median of 5:
   `[...xs, 1]` and `[...xs, ...ys]` with 1,000,000 elements
   are within the noise of the pin; `[...xs, f()]` states its
   time and its allocation count beside the pin.
5. `tools/gate.sh full`: exit 0.

### 434.3 The form

- `Expr::can_write_spread_source`
  (`compiler/src/hir/spread_effect.rs`) is the classification of
  rule 4. It names each of the 40 expression kinds. The decision
  "this literal takes the ordered form" is one method on the HIR
  literal.
- The ordered form (`codegen/src/lir/ordered_spread.rs`) makes
  the result one time, pushes a non-spread element, and appends
  a spread at its position with the builtin `ArrayAppend`
  (`subscript_rt_array_append`,
  `subscript_rt_array_append_fixed`, and the walkers of a `Set`
  and a `string`). The call reserves room for the later
  non-spread elements. A source that needs a conversion keeps a
  loop over its elements.
- A `FixedArray` source of an append carries the acquire of its
  counted elements as a stored operand, as the one-instruction
  form does. The verifier derives the owner action of an append
  from the type of the source operand.
- The rule "a source element type enters a destination element
  type" is one function (`codegen/src/lir/spread_compat.rs`).
  The two verifier arms and the ordered lowering call it.
- `codegen/tests/spread_owner_table.rs` runs 6 source forms,
  13 element kinds, and 3 relations of the destination type in
  the ordered form and in the one-instruction form, in the
  interpreter and the dev tier, against a sequence that the
  test computes; it asserts 99 accepted and 68 rejected
  combinations with their codes. Cost: 10.9 s in a debug
  build, of which the JIT runs take 9.4 s.

Cost, ship tier, median of 5, in ms (pin / new); the live
allocation counts are equal to the pin in each row.

| Form | `i32` | `string` | class |
|---|---|---|---|
| `[...xs, f()]`, 1,000,000 elements | 9.88 / 8.38 | 45.56 / 49.98 | 48.77 / 47.07 |
| `[...xs, f(), ...ys, g()]`, 1,000,000 elements | 10.11 / 8.81 | 46.70 / 53.59 | 49.31 / 48.08 |
| `[...p, f()]`, 3 elements, 1,000,000 times | 36.45 / 32.31 | 51.41 / 46.71 | 46.58 / 43.92 |
| `[f(), ...p, g()]`, 3 elements, 1,000,000 times | 59.85 / 55.95 | 85.50 / 82.34 | 80.04 / 74.71 |

A `Set` source (100,000 elements, 300 times): 350.6 / 351.5. A
`string` source (10,000 code points, 300 times): 479.6 / 480.6.

### 434.4 Open

1. A wrong program loses one trap of the dev tier:
   `Context.free(xs); const r = [...xs, f()];` gave
   `use-after-delete` at the pin and reads the freed block now,
   because the result takes the block. The pin has the same
   hole where an allocation is between the release and the use
   (`[0].concat(freed)`). A wrong `Context.free` is by design
   (invariant 6).
2. `subscript_rt_array_append` and
   `subscript_rt_array_append_fixed` are copies of the spread
   walkers with a reserve. They agree; the table test and the
   runtime unit tests hold them.
3. The interpreter reports the position `<builtin>:1:1` for a
   trap inside an append, as for `ArrayPush`; the
   one-instruction form reports the position of the literal.
4. The table test checks and lowers each program one time for
   the interpreter and one time for the JIT run: the public JIT
   entry takes source files.
5. No run of the interpreter on review-generated programs; no
   hot reload run; no forced allocation failure in a compiled
   program.
6. Files near the limit: `runtime/src/context/memory.rs` 1,847
   lines, `codegen/tests/support/lir_facts.rs` 1,816.

### 434.5 Phase Review

Seven rounds of the coding agent and three reviews.

- Rounds 1 to 3 selected the lowering by its cost. Round 1
  appended one element at a time (1.75 to 2.4 times the pin for
  1,000,000 elements). Round 2 copied each source at its
  position (1.6 times the pin and two times the allocations for
  a 3-element source). Round 3 has the bulk append with a
  reserve. The first text of rule 3 forbade a copy and led to
  the form of round 1; the planner corrected it.
- Review 1 (round 3): CRITICAL 0, MAJOR 1, MINOR 7. The
  classification held in 5,856 programs that ran, each equal to
  `node`; the pin differs from `node` in 3,319 of them. The
  MAJOR, realistic: an ordered spread of a `FixedArray` source
  with `Promise` or `Generator` elements trapped or gave a
  wrong value in the dev tier, and the ship C did not compile;
  each tier decided the owner action for itself. No entry held
  the form, so the gate of round 3 passed.
- Review 2 (rounds 4 and 5): CRITICAL 0, MAJOR 1, MINOR 6. The
  owner class is closed: 1,359 of 1,365 accepted programs equal
  `node` (the other 6 differ by the reviewer's JavaScript model
  of a `FixedArray`), 544 programs with a suspension in the
  literal, 460 in the ship tier. The MAJOR, realistic: a `Set`
  or a `string` source into a nullable destination
  (`[...names, pick()]` into `(string | null)[]`) stopped the
  build; the verifier held the element rule two times, and the
  copy of the append had no widening for these sources.
- Review 3 (round 6): CRITICAL 0, MAJOR 0, MINOR 4. 4,722 pairs
  of one literal in the two forms: no pair differs. 20 places
  that name the one-instruction form were read against the
  ordered form; one has no counterpart (item 1 of §434.4).
  Round 7 changed the table test only (it asserts the status
  and the code of each combination; 18.6 s to 10.9 s); the
  production diff is equal before and after it.

The two MAJOR findings have one cause: the new operation wrote
a rule of the existing operation again. The answers are the
stored operand of the source and the one function of the
element rule.

Gate, on the tree of round 7: `gate full 99b0c59f… dirty:43 debug 4801/0/10 release 4778/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0`. The golden that moved
is the LIR snapshot (the entries with an async function or a
generator). The gate of round 3 passed too and did not see the
finding of review 1. No gate ran on the trees of rounds 4 to 6. The Linux and Windows
gates did not run.

Red at the pin `99b0c59f`: `a598`, `a599`, and `a601` (the
output differs from `node`). `a600` is a control: a `FixedArray`
source is a copy, so the pin is right; the entry fails on the
tree of round 3.

Existing files: `check` of 1,477 files equals the pin; `run`
differs for `a598`, `a599`, and `a601` only. The emitted C of
an accept entry with no later writer after a spread is
byte-equal; `a553`, `a591`, and `a592` have a later writer and
keep their output.

Corrections to the handoffs: rule 3 forbade a copy before a
cost was measured; the handoff of round 6 asked for `a600` to
be Red at the pin, which the value form of a `FixedArray`
excludes.

