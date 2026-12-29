<!-- §442 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 442. An absent descriptor member in JSON and in a fallback

*(Added 2026-12-30.)* Origin: backlog item 98; the review of
§441.

Problem, measured at `fc090b18`. `rs?: A` with no initializer
is an absence-capable member (§43) of the descriptor `C`, and
`n!: i32` is a required member. `tsc` accepts each row.

| Program | Here | `node` |
|---|---|---|
| `const c: C = { n: 1 }; JSON.stringify(c)` | the process stops (dev: a signal; no diagnostic) | `{"n":1}` |
| the same for a nested member and for an element of `C[]` | the process stops | the member is not in the text |
| `JSON.parse<C>('{"n":1}')` | trap: `expected A, found no field` | an object with no `rs` |
| `function f(q: C \| null) { const k: A = q?.rs ?? "y"; }`, `f({ n: 1 })` | the process stops | `y` |
| `const k: A = c.rs ?? "y";` | S100: the member needs a presence test | `y` |

With the member in the literal, rows 1 to 4 run. §43.2 states
that the formatting table of the alias never sees the absent
value, because each read is in a presence arm. `JSON.stringify`
and the last link of an optional chain read the member with no
presence arm. S012 names `??` as the form for an optional
chain, and an optional alias parameter takes `p ?? e` (§429).

### 442.1 Rules

1. **`JSON.stringify` leaves an absent member out.** The object
   has no key for it, at each depth. A present member is
   written as before.
2. **`JSON.parse` reads a document with no such key as
   absence.** The key with a member of the alias gives that
   member. The key with `null`, or with a string outside the
   alias, keeps the mismatch.
3. **`o.name ?? e` is accepted for an absence-capable member.**
   `e` checks against the alias. The value is the member if it
   is present, and `e` if it is absent. `e` evaluates only if
   the member is absent.
4. **`q?.name ?? e` gives `e` if `q` is `null` or the member is
   absent.**
5. **No other read changes.** A read with no presence test
   outside rules 3 and 4 keeps its S100, and an optional chain
   with no fallback keeps its S012.
6. **No tier prints or passes the absent value.** If a path
   formats the absent value of an alias as a string, that is a
   defect of the build, and the LIR verifier or the lowering
   reports it; the process does not stop at run time.

### 442.2 Acceptance

1. Accept entries, Red at the pin: `JSON.stringify` with an
   absent and a present member, nested and in an array (the
   pin stops); `JSON.parse` with the key and with no key, and
   a round trip (the pin traps); `q?.name ?? e` with a `null`
   receiver, an absent member, and a present member (the pin
   stops); `o.name ?? e` in an argument, a declaration, a
   `return`, and a template, with a right operand whose effect
   shows that it evaluates only for absence (the pin: S100).
   Each golden is hand-checked. `js-comparable: no`, with the
   Q33 reason.
2. A trap entry or a unit test: `JSON.parse` with `null` and
   with a string outside the alias keeps the mismatch text.
3. A unit test for rule 5 with its control, and one for each
   rule that a corpus entry does not show. Each states its
   cost.
4. The three tiers give one output for each accept entry.
5. No entry of `corpus/` and no file of `examples/` changes
   its verdict or its output, apart from the new entries.
6. `tools/gate.sh full`: exit 0.

### 442.3 Not in this section

- An absence-capable member of a type that is not an alias.
- A template span or an equality operand with no presence
  test.
