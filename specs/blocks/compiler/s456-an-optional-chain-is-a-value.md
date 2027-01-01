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
   set of §195.1 rule 1. The last step is a member read or a method
   call.
2. If the last step has the type `T | undefined`, the chain has the
   type `T | undefined`.
3. **The chains that stay rejected (S012, the present text).**
   - The last step has the type `T | null`. The type
     `T | null | undefined` has no representation (§195.1 rule 3).
   - The last step has a type outside the set of §195.1 rule 1:
     a number, a `boolean`, an enum, a value class, `void`.
   - The type of the last step names a type parameter.
   The rules of §441 and §442 for a member of a descriptor class
   do not change.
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
  rule 6; rule 8 (the HIR of the two positions is equal to the HIR
  at the pin); a control for each silent row.
- The three tiers give the golden of `a644`.
- No golden of an entry at the pin changes.
- `check` of the corpus costs the same as at the pin, inside the
  noise of the measurement.

### 456.3 Open

1. Rule 6: the receiver has no fact after a test of the chain.
2. A chain whose last step is a number or a `boolean` is rejected
   in a comparison: `if (a?.x === 1)`. `tsc` accepts.
3. Rule 3: a type parameter at the last step.
