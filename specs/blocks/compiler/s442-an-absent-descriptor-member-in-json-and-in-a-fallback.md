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
   The value is the member if it is present, and `e` if it is
   absent. `e` evaluates only if the member is absent. The
   type of the expression is what the `??` rule gives for a
   left operand `A | undefined`, as for an optional alias
   parameter (§429): a `string` right operand gives a
   `string`, `null` gives `A | null`. *(Changed 2026-12-30
   after the review of round 1: the rule checked `e` against
   the alias, and `q?.name ?? "text"` and `q?.name ?? null`,
   which ran, were rejected.)*
4. **`q?.name ?? e` gives `e` if `q` is `null` or the member is
   absent.** The type follows rule 3.
5. **No other read changes.** A read with no presence test
   outside rules 3 and 4 keeps its S100, and an optional chain
   with no fallback keeps its S012.
6. **No accepted program formats or passes the absent
   value.** The checker rejects each read with no presence
   fact (rule 5), and the JSON helpers and the two `??` forms
   test the presence. The build has no total check for this:
   an LIR alias type holds no presence fact.

7. **The fallback of `??` occurs one time in the HIR**, for a
   chain with any number of tests. The form that builds the
   condition does not copy it. A copy gave a lambda in the
   fallback two owners (`q?.name ?? xs.map((s) => s)` was
   rejected with an internal text) and doubled the code of
   each level of a nested `??`. A chain with two tests had the
   copy before this section (`q?.k?.s ?? f(() => "y")`).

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

### 442.4 The form in the code

- `check/json.rs`: the `stringify` helper tests the presence
  of an absence-capable member and writes no key and no comma
  for absence; the `parse` helper builds the absent value
  where the document has no key.
- `check/expr/nullable_operator.rs`: the presence test of the
  member is one more test of the plan of `??`.
  `nullish_result_type` gives the type, as for each other left
  operand. `render_nullish_cond` joins the tests in order with
  `&&` into one `Cond`; the fallback is its `else`.
- Accept: `a621` to `a627`. At the pin, `a621`, `a622`, and
  `a624` stop the process, `a623` traps, `a625` and `a626` have
  S100, and `a627` has the internal S100 of two lambda owners.
- The C of five older accept entries changed with the form of
  the condition (`a177`, `a552`, `a609`, `a611`, `a613`); each
  output is the same. Two entries of the LIR text golden
  moved (`a611`, `a613`).

### 442.5 Open

1. A `let` that one link of a chain assigns and a later link
   reads (`q?.mk(s = "z")?.mk(s)?.id ?? "n"`) ran and is now
   S100 "read before assignment". The assignment pass has no
   state for the true path of `&&`; `if (a && f(s = 1)) { s }`
   has the same S100 at the pin (backlog item 102). Contrived.
2. After a presence test, a chain with a call between the test
   and the chain (`nop(); q?.rs.toUpperCase() ?? "n"`) ran and
   is now S100. The plain read `q.rs.toUpperCase()` in that
   place is S100 at the pin too. Contrived.
3. `o.rs ?? p.rs ?? e` with no parentheses, `o.rs ??= e`, and
   `q?.rs !== undefined` stay rejected; `tsc` accepts each.
4. `check/json.rs`: the parse constructor has an arm that
   gives -1 for a type that is not a string alias. No program
   reaches it. The stringify body builds the presence
   expression for each field and uses it for an
   absence-capable field only.
5. Not run by a review: the interpreter outside the corpus, a
   release counter for the stored operands of a chain, hot
   reload, a C host that reads the descriptor.

### 442.6 Phase Review

Three jobs of the coding agent in three rounds, and three
reviews.

- Round 1. Cause of the stops: the JSON helper and the last
  link of a chain gave the absent discriminant to the string
  view of the alias, which reads it as an index of the table.
  2,308 corpus and example runs equal the pin.
- Review 1: CRITICAL 0, MAJOR 1, MINOR 6. 177 programs: no
  accepted program stops or has a wrong value. MAJOR: rule 3
  of the contract checked the fallback against the alias, and
  `q?.name ?? "text"` and `q?.name ?? null`, which ran at the
  pin, were S100. The contract was wrong; rule 3 changed.
- Round 2 gave the two forms to `nullish_result_type`.
- Review 2: MAJOR 1, MINOR 3. 2,484 programs (23 right
  operands, 36 contexts, three forms) agree with `tsc`, with
  `node`, and with the parameter form `m ?? e`. MAJOR: the
  condition copied the fallback one time for each test, and
  the presence test made two tests of a chain with one `?.`.
  `q?.rs ?? names.map((s) => s)` ran at the pin and had the
  internal S100 "lambda identity has two owners". A nest of
  depth 10 emitted 1,330,966 bytes of C (the pin: 19,280).
  The copy was at the pin for a chain with two tests. Rule 7.
- Round 3 changed the form of the condition. A nest of depth
  12: 21,011 bytes at the pin, 23,946 now.
- Review 3: CRITICAL 0, MAJOR 0, MINOR 1 (item 1 above). 265
  new programs with traces over chains of zero to four tests,
  in the dev and ship tiers: each link evaluates one time, no
  link evaluates after a failed test, and the fallback
  evaluates one time. The 2,687 programs of review 2 have the
  results of round 2, apart from the programs that the copy
  rejected. 59 older entries with `?.` or `??` give their
  goldens in the ship tier. A nest of `q?.k?.s ?? …` at depth
  8 does not end in 20 s at the pin and costs 0.14 s now.
- The full gate had exit 0 on the trees of rounds 1 and 2, each
  with its MAJOR: the corpus had no entry with a `string`
  fallback after a chain on such a member, and none with a
  lambda in a chain fallback. `a626` and `a627` hold them now.
- No review read a tree later than round 3; round 3 is the
  last tree.

Gate: `gate full 040358b325a6f5d5fc57dee8f2cf887a146238b3 dirty:25 debug 4845/0/10 release 4822/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0`. The Linux and Windows gates did not run.
