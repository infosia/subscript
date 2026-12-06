<!-- §409 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 409. A value class has a nullable form

*(Added 2026-12-07.)* Origin: a downstream request of 2026-12-07,
measured at `fdd785fa`.

Problem, measured at `fdd785fa` with the release CLI.

1. **`V | null` is S011 for a source `@ValueType` class `V`.** A
   function with the result `Caps | null`, where `Caps` is a
   `@ValueType` class of two `u32` fields, gives "unions are limited
   to `Ref | null` and the `A | null` of a string-literal alias `A`;
   `Caps | null` is neither". The same program with no `@ValueType`
   line prints `maxSubpasses=4` and `none=true`.
2. **A boundary value class has the form.** With a mirror class `Pt`
   of two `u32` fields (`subscript bind` of a one-struct header), the
   result `Pt | null`, a local, an array element `(Pt | null)[]`, a
   `Map` value, a type argument of a generic function, `??`, and
   `a?.f ?? d` check. The ship tier prints the values below.
   - A store of a `Pt` value into a `Pt | null` place copies:
     `let n: Pt | null = v; n.a = 5` after a test leaves `v.a` at 3.
   - A narrowed place is the box: `x.a = 9` after `x != null` makes a
     later `x.a` read 9.
   - A store of a `Pt | null` value copies the reference:
     `const y: Pt | null = x`, then `x.a = 9`, makes `y.a` read 9.
   - A copy out of the box is a copy: `const c = x; c.a = 7` leaves
     `x.a` at 9.
3. **No other form keeps value semantics and the absence.** A
   reference class gives the record reference semantics. An alias of
   the boundary class exposes a mirror class in the API of the
   downstream library. The downstream result is the tiled limits of
   a GPU adapter, or `null` when the backend has no such extension.
4. **`tsc` accepts each form of rule 1.** A class with a decorator is
   a class to `tsc`, and `C | null` is a plain union.

The box of §33.5 is the one nullable form of a boundary value class.
Its rules do not read the boundary: a box is a Context allocation that
holds a copy of the value. So one rule covers a source value class
too, and the form of a value record does not depend on its origin.

### 409.1 Rules

1. **The form.** `V | null` is legal for each value class `V`, a
   source `@ValueType` class and a boundary value class alike. It is
   legal in each position where `B | null` of a boundary value class
   `B` is legal, and rejected in each position where `B | null` is
   rejected. A field of a `@ValueType` class stays rejected (C2: a
   value class holds no nullable field). A host entry parameter and
   result stay rejected (C18).
2. **The representation is the box of §33.5.** A `V | null` place
   holds `null` or a managed reference to a heap copy of `V`. §33.5
   rules 1, 2, and 4 apply with no change: a store of a `V` value
   allocates a box and copies; a store of a `V | null` value copies
   the reference; a read through the narrowed place reads and writes
   the box; `const c: V = x` and `const c = x` copy out. §124 rule 1
   applies: a field of a boxed value is a shared location. A
   narrowed place has the type `V`, so a store of it into a
   `V | null` place copies into a new box; a store of the same
   binding with no narrowing copies the reference. `node` gives one
   object in each case.
3. **What stays boundary-only.** §33.5 rule 3 (a foreign call reads
   the box) and rules 9 and 10 (an embedded header boxes its
   extension) apply to a boundary value class only. A source value
   class has no mirror position, and no source class is an embedded
   header.
4. **Operations.** The null tests, the narrowing, `??`, `??=`, and an
   optional chain take the rules of a boundary value class. `===`
   between two `V | null` operands and a template operand of type
   `V | null` stay rejected, as for `B | null`. `includes`,
   `indexOf`, and `lastIndexOf` on an array of `V | null` elements
   compare the box reference, so they are rejected with the reason of
   `===`. The text names a loop with a null test and a field
   comparison as the fix.
5. **Layout and alignment.** The payload of a box has the size and
   the alignment of `V`, an alignment override of §62 included. A box
   of a `V` with `@ValueType({ align: 16 })` has a payload address
   that is a multiple of 16.
6. **Reload.** The reload fingerprint hashes the fields of each
   class (§261), so a layout change of `V` changes it with no new
   input. This rule adds no test: a test of it cannot fail.
7. **One classification.** The handle kind of `Nullable(Class(V))` is
   the value box for each value class. The predicate that selects the
   box reads "value class", not "boundary value class". Each site
   that needs the boundary (rule 3) reads a separate predicate. The
   handle kind and the predicate take the name "value box":
   `HandleKind::ValueBox` and `value_box_class`.
8. **The box conversion is a HIR node.** A flow of a `V` value into
   a place of type `V | null` is the node `ExprKind::BoxValue`, with
   the type `V | null`. One pass in the final pass of the checker
   places it, at each flow site of the form: a store, an argument of
   each callee kind (a built-in and a standard operation read the
   parameter types of `operation_signatures`, §83), a result, a
   `yield`, an array literal element, an arm of a join, and the right
   operand of `??` and `??=`. The pass reads each node kind with no
   wildcard arm. A spread of a `V[]` operand into an array literal of
   `V | null` elements carries the conversion on its
   `ArrayLitElem` and lowers to one box for each element; a
   `FixedArray<V, N>` operand is such a spread too. A `fill` with a
   `V` argument on an array of `V | null` elements is a store into
   each element, so it carries the conversion on the call and lowers
   to one box for each element, not one box that each element
   shares. The
   allocation site of a box (§20) and its lifetime site come from the
   node, so a read-through operand of a built-in sees a handle.
   The left operand of `??` is not a flow site. If the result of
   `x ?? d` has the type `V | null`, a non-null `x` gives its
   reference, with no box, as a store of `x` does. If the result has
   the type `V`, the result is a `V` value, and a store of it into a
   `V | null` place boxes a copy. An optional chain on the left of
   `??` follows the same rule.
9. **No other site boxes.** The lowering converts a `V` to
   `V | null` only for a `BoxValue` node and a converting spread.
   `coerce_operand` does not box. The LIR verifier rejects a
   `Data(Class(V))` operand, with `V` a value class, where the
   consumer declares `V | null`: a store, an argument, a result, a
   `yield` against the element type of the generator, and an array
   element against the element type of the array. So a flow site
   that rule 8 misses is an internal error at the build, not a
   wrong value. An embedded header box of §33.5 rule 9 keeps its
   own instruction.
10. **Messages.** The S011 text and its "why" name a value class among
   the types that have a nullable form. A rejected field of rule 1
   keeps its C2 text. The tutorial text of `Ref | null` names a value
   class.

### 409.2 What does not change

- `T | null` for an integer, a float, `boolean`, and an enum stays
  S011.
- §406: the optional parameter `x?: V` keeps its form.
- A value of `V` has no null test.
- `JSON.stringify` and `JSON.parse<D>` reject a class with a field of
  type `V | null`, as for `B | null`.

### 409.3 Acceptance

1. Red first, at the pin `fdd785fa`: each accept entry is S011.
2. Accept entry `a552-a-nullable-value-class`, `js-comparable`. It
   has the reproducer of the request; a parameter, a local, a field
   of a reference class, a result of a method, and a static field of
   type `V | null`; `(V | null)[]`; `V | null` as a type argument of a
   generic function; the four null tests; `??` and `?.`; a write
   through a narrowed place and a later read; two `V | null` bindings
   that hold one box. Each form in it gives the `node` output.
3. Accept entry `a553-a-nullable-value-class-copies`, not
   `js-comparable` with the reason C2. It has: a store of a `V` value
   into a `V | null` place and a write through the place, after which
   the source `V` is unchanged; a copy out of the narrowed place and a
   write to the copy, after which the box is unchanged; a box of a
   `@ValueType({ align: 16 })` class in an array of three elements,
   each read back.
4. Reject entries, each with a measured `tsc:` header:
   `r652` a field `W | null` of a `@ValueType` class (rule 1, C2);
   `r653` `===` between two `V | null` operands (rule 4);
   `r654` a host entry parameter `V | null` (rule 1, C18).
5. Unit tests of the checker for rules 1 and 4, each with the code
   and the text of the diagnostic, and one test that the suggested
   form of each changed diagnostic checks.
6. A LIR test: a `V | null` local of a source value class lowers to
   the value box, and the verifier accepts the module. A dev-tier
   test reads the payload address of an aligned box (rule 5).
6a. Rule 8 and 9: a HIR test shows a `BoxValue` node at each flow
   site kind of rule 8. A LIR verifier test builds each consumer of
   rule 9 with a `Data(Class(V))` operand, and the verifier rejects
   each; a positive control with the box passes. `a553` gains a
   `yield` of a `V` into `Generator<V | null>`, a spread of a `V[]`
   into a `(V | null)[]` literal, `getOr` with a `V` default on a
   `Map<K, V | null>`, and the same three forms for a boundary value
   class if the corpus has a mirror for it. A reject entry `r655`
   has `includes` on a `(V | null)[]` (rule 4).
7. The downstream reproducer of the request prints `maxSubpasses=4`
   and `none=true` on the dev tier and the ship tier.
8. `tools/gate.sh full` passes. The LIR text snapshot moves only by
   the new spelling of rule 7, if the snapshot holds the old one.

### 409.4 Sections this one amends

- §33.5: the box rules hold for each value class; rules 3, 9, and 10
  stay boundary-only.
- §124 rule 1: "a boundary value class" reads "a value class".
- §407.2: the `@ValueType` item.
- `collisions.md` C7: value-class-with-null leaves the rejected list.

### 409.5 Corrections

*(2026-12-07, Phase Review 1.)* The first implementation converted a
`V` to `V | null` in `coerce_operand`, at each site that called it. A
`yield`, a spread, and a read-through built-in argument did not call
it: a `yield` of a `V` gave `null` or a stopped process, a spread
gave `null` elements, and `getOr`, `includes`, and `indexOf` with a
`V` argument gave an internal error, on each tier. The mirror class
`Pt` gave the same results before this section. Rules 8 and 9 make
the conversion one node of the form and make a missing site an
internal error at the build. Rule 4 gains `includes`, `indexOf`, and
`lastIndexOf`. Rule 6 drops its test, because the fingerprint hashes
each class.

*(2026-12-07, Phase Review 2.)* `fill(v)` with `v: V` on a
`(V | null)[]` stored one box in each element, so a write through one
element changed each element, on both tiers. A spread of a
`FixedArray<V, N>` into a `(V | null)[]` literal was an internal
error. Rule 8 names both forms. Rule 2 states the copy of a narrowed
place.

*(2026-12-07, Phase Review 3.)* `x ?? d` with two `V | null` operands
gave a copy of a non-null `x`, on both tiers; `node` gives one
object. The checker renders `??` as a conditional whose arm is the
narrowed `x`, and the pass boxed that arm. Rule 8 states that the
left operand of `??` is not a flow site.

### 409.6 Request text that this section does not take

The request states, as its criterion 2, that a write to a field of
the narrowed value does not change a second read of the same nullable
value. §33.5 rule 2 makes the narrowed place the box, so the second
read sees the write. Rule 2 above keeps that rule, because the request
asks for one form for a source and a boundary value class. The copy
the request names is the copy out (`const c = x`), and `a553` covers
it.
