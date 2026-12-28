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
