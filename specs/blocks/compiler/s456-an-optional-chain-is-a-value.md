<!-- §456 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 456. An optional chain is a value

*(Added 2027-01-01.)* Origin: §455.3 item 2; backlog item 111.

Problem, measured at `e0660ac3` with the release CLI, `tsc`, and
`node`. `a` is `A | undefined`. `A` has the fields `k: B`,
`s: string`, `xs: i32[]`, `x: i32`, `f: A | undefined`, and
`g: A | null`, and the method `me(): B`.

| Form | `e0660ac3` | `tsc` | `node` |
|---|---|---|---|
| `const v = a?.k;` | S012 | accepts | runs |
| `const v: B \| undefined = a?.k;` | S012 | accepts | runs |
| `return a?.k;` in a function of the result `B \| undefined` | S012 | accepts | runs |
| `take(a?.k)` for a parameter `B \| undefined` | S012 | accepts | runs |
| `h.b = a?.k;` for a field `B \| undefined` | S012 | accepts | runs |
| `if (a?.k) { … }`, `if (a?.k !== undefined) { … }` | S012 | accepts | runs |
| `const v = a?.me();`, `a?.s`, `a?.xs`, `a?.f` | S012 | accepts | runs |
| `a?.k ?? new B()`, the statement `a?.me();` | runs | accepts | runs |

C7 gives the reason of the S012: the chain has the type
`T | undefined`, and only a function result had that type. §195.1
rule 6, §451, and §455 removed the reason: the `undefined` spelling
is the whole type of an expression, of a local, of a field, and of
a parameter. The written form
`a === undefined ? undefined : a.k` runs at `e0660ac3` in each
position of the table.

### 456.1 Rules

1. **The type.** An optional chain whose last step has the type `T`
   is an expression of the type `T | undefined`, if `T` is in the
   set of §195.1 rule 1. The last step is a member read, an
   element read, a method call, or a call of a field of a function
   type.
2. If the last step has the type `T | undefined`, the chain has the
   type `T | undefined`. This includes the `V | undefined` of a
   value class `V` (§409).
3. **The chains that stay rejected (S012, the present text).**
   - The last step has the type `T | null`. The type
     `T | null | undefined` has no representation (§195.1 rule 3).
   - The last step has a type outside the set of §195.1 rule 1:
     a number, a `boolean`, an enum, a value class, `void`, a
     `Promise`.
   - The last step has the type of a string-literal alias. The
     alias has no `undefined` spelling (§455.1 rule 2).
   - The type of the last step names a type parameter.
   - The last step is a read of a defaulted optional member or of
     an absence-capable member of a descriptor class (§441, §442).
     The read has its own rules for absence, and the comparison
     `d?.l === undefined` has no correct value under them.
   The text of the S012 names the type of the chain one time:
   a last step of the type `T | undefined` gives `T | undefined`.
4. **The value.** The chain evaluates each receiver one time, in
   source order. If a tested receiver is absent, the value of the
   chain is the absent value, and no later step runs. If each
   tested receiver is present, the value is the value of the last
   step. These are the tests of the `??` form (§82.3).
5. **The uses.** The chain is an ordinary expression of its type.
   Each rule for a value of the type `T | undefined` applies with
   no change: §195.1 rules 2, 6, and 7, §447, §450, §451, and
   §455. These uses follow:
   - the initializer of a local, with an annotation or with none;
   - a `return`, an argument, and a store to a local, a field, or a
     module variable of the type;
   - a truth test (§447) and a comparison with `undefined`;
   - a branch of a conditional.
   A conversion to `T | null` is S012 (§195.1 rule 2).
6. **No fact for the receiver.** A test of the chain gives no fact
   about a receiver. `if (a?.k !== undefined) { a.k }` is rejected
   as the read of `a.k` is with no test of `a`; `tsc` accepts.
7. **The context.** A call at the last step takes the contextual
   type of the chain with the absence removed, as the left operand
   of `??` does (§232 rule 1).
8. **The two positions of §82.3 do not change.** The left operand of
   `??` and the expression statement keep their verdict, their HIR,
   and their output.
9. **The form.** The value lowers to the null tests of the `??`
   form and to the absent value of the `undefined` spelling. No HIR
   node kind, no LIR instruction, no runtime function, and no
   layout changes. The cost is the cost of the written form of the
   problem statement.

### 456.2 Acceptance

- Accept entry `a644-optional-chain-value`, `js-comparable`. Each
  position of rule 5 prints a value for a present receiver and for
  an absent receiver. The entry has a chain of two tested
  receivers, a last step that is a call, a last step of the type
  `T | undefined`, a `string` last step, and an array last step.
  One receiver has an effect that the output counts (rule 4).
- Reject entry `r768-optional-chain-null-conversion`:
  `const v: B | null = a?.k;` is S012; `tsc` gives TS2322.
- Reject entry `r769-optional-chain-two-absences`:
  `const v = a?.g;` for `g: A | null` is S012; `tsc` accepts.
- `r178` and the witnesses `a-s217` and `a-s218` keep their verdict,
  their code, and their text (a number at the last step).
- Unit tests: each row of rule 3 with a control that is accepted;
  rule 6; a control for each silent row.
- Rule 8: for each accept entry with `?.`, the emitted C and the
  output are equal to the pin.
- The three tiers give the golden of `a644`.
- No golden of an entry at the pin changes.
- `check` of the corpus costs the same as at the pin, inside the
  noise of the measurement.

### 456.3 Open

1. Rule 6: the receiver has no fact after a test of the chain.
2. A chain whose last step is a number or a `boolean` is rejected
   in a comparison: `if (a?.x === 1)`. `tsc` accepts.
3. Rule 3: a type parameter at the last step, a `Promise` at the
   last step (`await c?.q()` gives S012 and S013, as at the pin),
   and a defaulted or absence-capable descriptor member.
4. A `string` chain as an operand gives a text with a correction
   that does not check: `print(`${a?.s}`)` says to narrow with
   `!== undefined`, and the test of the chain gives no fact for
   a second chain. The form that checks is a local:
   `const s = a?.s; if (s !== undefined) { … }`. The same text
   is at `a?.s + "x"` and at `switch (a?.s)`. Realistic.
5. The statement `a?.k;` gives S012 with a text that says to use
   the chain as a statement. The pin is the same.
6. `(a?.k)?.n` is S100 with the text of a receiver that is not
   nullable: the checker reads it as `a?.k?.n`. The pin is the
   same. `tsc` accepts. Contrived.
7. `a?.s.at(9)` stops with the range message of `at`, as
   `a?.s.at(9) ?? "d"` does at the pin (`stdlib.md`, `at`).
8. `a644` has no line with the first receiver present and the
   second absent. The reviewer ran it: the output equals `node`.
9. `r768` and `r769` are S012 at the pin: they are controls, and
   `a644` is the entry that is Red at the pin.

### 456.4 Amended sections

- §82.3 and C7: the chain is legal as a value (rules 1 to 5).
- §455.3 item 2 is closed for a last step of the type
  `T | undefined`.

### 456.5 Phase Review

*(Added 2027-01-01.)* Two rounds and two reviews, each review by
a fresh reviewer on the tree against `ef85300a`.

- Round 1: rules 1 to 9 in two checker files, with the plan and
  the conditional of the `??` form. The matrix of the coding
  agent: 1,693 programs, 757 accepted, none that `tsc` rejects;
  each accepted program equals `node` for a present and for an
  absent receiver; 30 equal on the ship tier. The 24 accept
  entries with `?.` give the emitted C and the output of the
  pin.
- Review 1, on the tree of round 1: CRITICAL 0, MAJOR 2, MINOR
  6. About 250 programs. MAJOR 1: a chain whose last step is a
  defaulted member of a descriptor class was accepted, and
  `d?.l === undefined` gave `false` where `node` gives `true`.
  The contract said that §441 and §442 do not change; at the
  pin the S012 of the chain was the rule that stopped the
  read, and the matrix had no descriptor axis. Rule 3 now
  names the member. MAJOR 2: a last step of the type
  `V | undefined` for a value class was rejected against
  rule 2.
- Round 2: the two findings, the text of the S012, the lists
  of the documents, `r422` as the S012 example again, the
  controls of the unit tests. The descriptor matrix: 495
  programs, 111 accepted, none that `tsc` rejects, each equal
  to `node`. The matrix of round 1 again: no verdict differs.
- Review 2, on the tree of round 2: CRITICAL 0, MAJOR 0, MINOR
  5. About 345 programs. The two fixes hold; no other last
  step with rules of its own was found (getters, static
  members, function-typed fields, `Map.get`, `find`, `pop`,
  mirror handles). None accepted that `tsc` rejects. Three
  programs of about 150 chain forms equal on the ship tier.
  The findings are items 4 to 8 above and the text of rule 1.
- Gate, on the tree of round 2 alone:
  `gate full ef85300a7a5864f19a4692bdbe600f0b264bb84c dirty:16 debug 4966/0/10 release 4943/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
- `check` of corpus/accept, median of five: 4.515 s at the pin,
  4.529 s after round 1.
- Not measured: the interpreter as a separate run, a Worker,
  hot reload, a run of a mirror class, the Linux and Windows
  hosts.
