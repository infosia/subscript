<!-- §427 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 427. JSON takes a nullable value class

*(Added 2026-12-28.)* Origin: backlog item 71 (§409.7 items 1
and 2), and the owner decision of 2026-12-28: JSON takes
`V | null`; a field `W | null` of a `@ValueType` class stays
rejected.

Problem, measured at `72507510` with the release CLI.

1. **`JSON.stringify` and `JSON.parse` reject a class with a
   field of type `V | null`**, where `V` is a source `@ValueType`
   class. With `class D { v: V | null = null; n: i32 = 1; }`,
   `JSON.stringify(d)` gives S014 "`JSON.stringify` cannot
   serialize `D`", and `JSON.parse<D>(…)` gives S014 "cannot
   deserialize `D`". `tsc` accepts both.
2. **The two parts of the form are JSON types.** A `@ValueType`
   value is a JSON type, and `C | null` of a reference class `C`
   is a JSON type (`specs/blocks/stdlib.md` §13). The check
   `json_serializable` (`compiler/src/check/json.rs`) admits a
   nullable type only if its inner type is an array, a string,
   or a class that is not a value class. §409 added `V | null`
   after that rule, and did not extend it.
3. **The representation needs no decision.** A `V | null` place
   holds `null` or a box (§409.1 rule 2). A narrowed place has
   the type `V`, and a store of a `V` value into a `V | null`
   place makes a box. A helper reads and stores through those
   two rules.

### 427.1 Rules

1. **`V | null` of a source value class `V` is a JSON type** if
   `V` is a JSON type. It is legal in each position where
   `C | null` of a reference class is legal for `JSON.stringify`
   and `JSON.parse`: the root type, a field of a reference class,
   an element of an array, and an element of a `FixedArray`.
2. **`JSON.stringify` writes `null` for a null place, and the
   document of `V` for a box.** The document of a box equals the
   document of the same value in a place of type `V`.
3. **`JSON.parse` takes `null` or the document of `V`.** `null`
   gives a null place. A document of `V` gives a new box with
   the value. A mismatch inside the value reports the path and
   the label as for a `V` field: the path of the field, then the
   path inside `V`.
4. **No other rule of §13 changes.** The escape set, the number
   rules, the cycle check, the order of the fields, an absent
   key, and the `undefined` forms keep their rules. A boundary
   value class is not a JSON type, so `B | null` stays rejected.
   A box holds no reference to itself, so a `V | null` field
   adds no cycle.
5. **The diagnostic names the form.** The S014 text of the two
   calls ends with "reference classes, and `T | null`" in place
   of "reference classes, and Ref | null".
6. **A field `W | null` of a `@ValueType` class stays rejected**
   (C2). The layout of a value class is the layout of the C
   struct (invariant 1), and the box is a managed reference.

### 427.2 Amendments

- `specs/blocks/stdlib.md` §13, the serializable types of
  `JSON.stringify` and the target types of `JSON.parse`:
  `T | null` of a string, an array, a reference class, or a
  source value class (§427).
- §409.7 item 2 closes. Item 1 stays, by the owner decision of
  2026-12-28.

### 427.3 Acceptance

1. Red at the pin `72507510`: each accept entry below gives S014.
2. An accept entry, `js-comparable`, in the three tiers:
   `JSON.stringify` of a class with a `V | null` field, with a
   value and with `null`; of a root `V | null` local with a value
   and with `null`; of `(V | null)[]` with the two kinds mixed;
   of a class two levels down. The output equals `node`.
3. An accept entry, in the three tiers: `JSON.parse<D>` of a
   document with a value and of one with `null`, a read of the
   parsed field after a null test, a write through the narrowed
   place that a later read sees, `JSON.parse<(V | null)[]>`, and
   a round trip (`stringify` of the parsed value equals the
   text). A caught mismatch inside the value prints the path
   `$.v.x`.
4. A trap entry: a non-finite number inside a boxed value, at the
   second call of the same type on a later line (§426 rule 8).
5. A checker test: `JSON.stringify` of a class with a `B | null`
   field of a boundary value class stays S014.
6. A `@ValueType` class with a `W | null` field stays S100 with
   the text of C2: the entry `r652` holds this form.
7. Helper counts: a class with a `V | null` field adds no helper
   set for each call (§426 rule 6); a test counts the helpers
   for 1 call and for 20 calls.
8. `tools/gate.sh full`: exit 0.

### 427.4 Not in this section

- A field `W | null` of a `@ValueType` class.
- `V | undefined` forms beyond what a reference class has today.

### 427.5 Open

1. The test of acceptance 5 asserts the field form of
   `JSON.stringify` only. A root `B | null` and `JSON.parse<D>`
   with a `B | null` field are S014 too (measured with the
   release CLI and a mirror file); no test holds them.
2. The serializer reads the box as a local of the declared type
   `V | null` with the expression type `V`. That is the form the
   checker makes for a narrowed place
   (`compiler/src/check/expr/nullable_operator.rs` builds the
   same node), and the lowering emits `NarrowNonNull` for it.
   The form has no constructor that the two sites share.
3. Not run: `Context.free` of a box before a `JSON.stringify`
   (a wrong free is by design, invariant 6), a worker, and the
   reload path.

### 427.6 Phase Review

One round of the coding agent, and one review by a reviewer with
no context, against the pin CLI: CRITICAL 0, MAJOR 0, MINOR 2.

- MINOR 1: a line of §409.2 still stated the rejection. Fixed in
  this commit.
- MINOR 2: §427.5 item 1.
- The reviewer ran 105 programs. 100 of them have a twin with a
  reference class in place of the value class: 97 pairs give the
  same output and the same trap position, and 3 differ by a
  rejection that this section does not change. Two parses share
  no box; each array element has its own box; a box that two
  fields share prints two times and does not trap as a cycle. The
  38 corpus entries with a JSON call differ from the pin only in
  the three new entries.
- The reviewer ran a release binary that was 69 s older than the
  last save of `compiler/src/check/json.rs`. After the gate, the
  binary of the gate ran the three new entries with their
  expected output, and the first program of the problem
  statement prints `{"v":{"x":2},"n":1}` and `3`.

Gate: `gate full 8904fccf… dirty:16 debug 4750/0/10 release
4727/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`. The
Linux and Windows gates did not run.

Red at the pin `8904fccf`: `a568` gives five S014, `a569` four,
`t131` two. `node` v24.22.1 prints each line of `a568`, and each
line of `a569` except the mismatch message (C6).

Helper counts for a class with a `V | null` field: 6 for
`JSON.stringify` and 11 for `JSON.parse`, with 1 call and with
20 calls.
