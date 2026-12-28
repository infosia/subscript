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

1. **A string-literal alias is a JSON type**, plain or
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
