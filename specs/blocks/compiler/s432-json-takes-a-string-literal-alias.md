<!-- §432 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 432. JSON takes a string-literal alias

*(Added 2026-12-28.)* Origin: backlog item 70 (owner decision of
2026-12-28 on its scope).

Problem, measured at `5185b9fe` with the release CLI, with
`type A = "x" | "y";`. `tsc` 5.9.2 accepts each program.

| Form | subscript |
|---|---|
| `JSON.stringify(d)` and `JSON.parse<D>(…)`, `class D { a: A = "x"; }` | S014 |
| the same with `a: A \| null = null` | S014 |
| `JSON.stringify(a)` with `a: A`; `JSON.parse<A>('"y"')` | S014 |
| a field `xs: A[]` | S014 |

A string-literal alias is a set of strings (§24), and JSON has a
string. The rejection has no reason in the data: the JSON text
of an alias value is the text of its member.

### 432.1 Rules

1. *(Amended by §433 rule 4: a nested `A | null` is a JSON type
   where a nested `string | null` is one.)*
   **A string-literal alias is a JSON type**, plain or
   wire-mapped (§52), in each position where a `string` is one:
   a root value, a field of a reference class and of a
   `@ValueType` class, an array element, and a `FixedArray`
   element. `A | null` is a JSON type as the whole type of the
   root value and of a field of a reference class. A nullable
   alias in each other place of the type that JSON gets (an
   array element, a `FixedArray` element, a field of a
   `@ValueType` class, a type argument) is not a JSON type:
   S014, as before this section. The JSON type walk reads the
   type of the `JSON.stringify` argument and of the
   `JSON.parse` target, so a binding, a parenthesis, or a call
   chain does not change the verdict. This section does not
   move the position check of §407 (rule 7): a program outside
   JSON keeps its verdict and its diagnostics.
2. **`JSON.stringify` writes the member text** as a JSON string,
   with the escapes of a `string` value. A wire-mapped alias
   writes the member text, not the wire value: the wire value
   is the C representation (§52). `A | null` writes `null` for
   the absence.
3. **`JSON.parse` reads a JSON string and takes the member that
   is equal to it.** A string that is no member, and a value
   that is no string, is a mismatch: the trap of a JSON type
   mismatch (C6), with the path, and the text "expected `A`"
   by the form that a class mismatch has today; the round
   reports the exact text. For `A | null`, a JSON `null` gives
   the absence. `node` accepts each string there; that is the
   divergence that the JSON mismatch rule has for each type.
4. **The cost comes from the declared data.** A parse of an
   alias value compares the string with the members of the
   alias: at most one comparison for each member. A stringify
   writes one constant text. No allocation is added to the
   parse of the alias value beyond what the parse of the JSON
   string does today (the round measures and reports; if the
   string token can be compared with no allocation, it is).
5. **The helpers of §426 hold the new forms**: one helper for a
   type and a direction, with the call position as an operand.
   The S014 text lists the alias among the accepted types.

### 432.2 Not in this section

- An enum in JSON (S014 today).
- `Map` and `Set` in JSON (rejected by the stdlib contract).
- The nested positions of `A | null` (§407.5 item 1).

### 432.3 Acceptance

1. An accept entry, `js-comparable`, in the three tiers, Red at
   the pin `5185b9fe` (S014): each position of rule 1, a plain
   and a wire-mapped alias, `A | null` with a member and with
   the absence, a member text that needs an escape (a quote, a
   backslash, a non-ASCII character), a round trip
   (`parse(stringify(v))`) for each position. The output equals
   `node`.
2. Trap entries, Red at the pin: a string that is no member (a
   field, a root value, an array element, with the path in the
   text), a number where an alias is expected, and a `null` for
   a plain `A`.
3. Reject entries: a nullable alias in an array element and
   in a `FixedArray` element of a `JSON.parse` target, and in
   an inferred array that `JSON.stringify` gets, are S014, with
   and with no binding. A control, not Red: a field of a
   `@ValueType` class keeps the S011 of §407.
4. A count test for rule 4: the live allocations of N parses of
   a document with an alias field are equal to those of the
   same document with a number field, and less than those with
   a `string` field (the control that the counter counts a
   string).
   The cost of the test is stated and measured.
5. `check` and `run` of each existing `.ts` of `corpus/` and
   `examples/` equal the pin, and the emitted C of each existing
   accept entry is byte-equal, except where the S014 text
   changes.
6. `tools/gate.sh full`: exit 0.

### 432.4 The form

- `json_serializable` (`compiler/src/check/json.rs`) decides for
  the two directions, before a helper is made. It admits a
  nullable alias only as the whole type of the root and of a
  reference-class field.
- `JSON.stringify` uses the conversion from an alias to its
  text (§43) and the string serializer.
- `JSON.parse` validates the document first. For an alias it
  compares the decoded token with each member through one
  runtime function, with no language string, and keeps the
  discriminant in the token; the construction reads it.
- The mismatch text is "TypeError: JSON.parse: document does not
  match D at $.a: expected A, found string" (`found number`,
  `found null`; `expected A | null` for the nullable form). The
  paths are `$`, `$.a`, and `$[0]`.
- 100 parses of a document retain 100 allocations with an alias
  field, 100 with a number field, and 200 with a `string`
  field.

### 432.5 Open

1. The nested positions of `A | null` (§407.5 item 1) are not
   moved. Measured by the reviews of this section, at the pin
   and at this tree, outside JSON: an inferred `(A | null)[]`
   checks and runs with the output of `node` in about 55 uses
   (`for…of`, `indexOf`, `includes(null)`, `pop`, `sort`,
   `fill(null)`, `reduce`, `concat`, `splice`, `switch`, `??`),
   in the dev tier, for a plain and a wire-mapped alias;
   `new Map<string, A | null>()` with no binding runs. The same
   types in an annotation are S011. This is input for the
   measurement round of the nested positions.
2. A one-member plain alias (`type A = "x"`) is S100 for a
   reason older than JSON, so JSON has no such form.
3. A process that stops at an uncaught trap ends with the code 1
   from `subscript run` and 3 from a built program. The trap
   text is equal. Not from this section.
4. Not run by a reviewer: the interpreter on generated programs,
   a mirror type in JSON, a worker.

### 432.6 Phase Review

Four rounds of the coding agent and three reviews, each by a
reviewer with no context, against the pin CLI, `node`, and
`tsc`.

| Review | CRITICAL | MAJOR | MINOR | Main finding |
|---|---|---|---|---|
| 1 (round 1) | 0 | 1 | 6 | `JSON.parse<(A \| null)[]>` with no binding checks |
| 2 (rounds 1 and 2) | 0 | 1 | 6 | the wider position check of round 2 rejects programs that the pin runs |
| 3 (rounds 1 to 3) | 0 | 0 | 2 | the reference text; no entry with a binding |

- No review found a wrong value. Review 1: 392 value programs
  (12,632 output lines) equal `node`; 15,840 mismatch messages
  equal a model of the label, the path, and the found kind; 81
  programs in the ship tier equal the dev tier. Members: a
  prefix of another member, the empty string, a quote, a
  backslash, a control character, an emoji, `"null"`, 300
  characters, 40 members. Wire values from -2147483647 to
  2147483647. No stale state of the discriminant in the token.
- The handoff of round 2 asked for a wider position check of
  §407 for the whole language. Review 2 measured the result:
  `for (const q of [p, nn])`, `cs().map((c) => c.a)` as a
  `for…of` subject, and `new Map<string, A | null>()` with no
  binding run at the pin and were S011; one wrong field gave
  four diagnostics in place of one. Round 3 took the change
  out: `compiler/src/check/nullable_alias.rs`,
  `expr/construction.rs`, `source_alias.rs`, and `tyres.rs` have
  no difference from the pin. Rule 1 has the corrected text:
  JSON decides from the type it gets.
- Review 3: 1,598 programs with a nested nullable alias in a
  JSON call, none accepted; 276 programs with a legal form, each
  accepted and equal to `node` (the pin rejects each, `tsc`
  accepts each); 89 programs outside JSON with exit code,
  output, and diagnostics equal to the pin. The decision is in
  one place, and no type passes it and then fails in a helper.
- Round 4 changed one sentence of the generated reference and
  added `r689` and test cases. No full gate ran after it; the
  compiler and CLI tests, clippy, and the format check passed.

Gate, on the tree of round 3: `gate full 96562719… dirty:41
debug 4780/0/10 release 4757/0/10 skips 2/0 clippy 5/10/12
goldens-moved 1 exit 0`. The golden that moved is the LIR
snapshot: rows of the two new intrinsics, and the shift of the
ids after them. The gate of round 2 passed too, and did not see
the finding of review 2: no accept entry holds an inferred
`(A | null)[]`. The Linux and Windows gates did not run.

Red at the pin `5185b9fe`: `a580` and `t132` to `t136` (S014).
`r686` to `r690` have the code of the pin (S014) and are
controls that the walk keeps the rejection; `r685` (S011) is a
control too.

Existing files: `check` and `run` of 1,459 programs equal the
pin, except the new entries and the S014 text that lists the
alias; the emitted C of 618 accept entries is byte-equal.

