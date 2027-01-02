<!-- §460 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 460. The `undefined` spelling in a logical assignment, a switch label, and a class index signature

*(Added 2027-01-02.)* Origin: §455.3 items 3 and 4; §458.3 items
3 and 5; backlog item 111.

Problem, measured at `ad098f4a` with the release CLI, `tsc`, and
`node`. `gu(n)` has the result `A | undefined`; `su(n)` has the
result `string | undefined`.

| Form | `ad098f4a` | `null` twin | `tsc` | `node` |
|---|---|---|---|---|
| `y &&= undefined`, `y \|\|= undefined`, `y ??= undefined` for a local `y: A \| undefined` | S012 | runs | accepts | runs |
| the same for an element `xs[0]`, a field `h.f`, and a module variable | S012 | runs | accepts | runs |
| `y &&= gu(0)` | runs | runs | accepts | runs |
| `switch (s) { case undefined: … case "a": … }` for `s` of `su(n)` | S100 and S012 | runs | accepts | runs |
| the same with the `undefined` label after `default`, and with a field as the subject | S100 and S012 | runs | accepts | runs |
| `[i: i32]: A \| undefined` in a class with the matching `get` and `set` | S012 | runs | accepts | C10 |

Each row is a position where §458 rule 1 gives the `null` twin a
legal form and the `undefined` spelling has none. JavaScript
gives `undefined` no behaviour of its own in these positions:
each operator tests the value, a label compares with `===`, and
a class index signature calls the declared accessor (C10).

### 460.1 Rules

1. **Logical assignment.** The right operand of `??=`, `||=`,
   and `&&=` is a contextual position of the `undefined` token
   (§458 rule 7) when the type of the place has the `undefined`
   spelling at its top level. The verdict, the result, and the
   narrowing facts are those of the `null` twin with the token
   `null`. This holds for each place that §199 permits.
2. **Switch subject.** A subject of the type
   `string | undefined` is legal. Its labels are string
   literals and the token `undefined`. The rules of §428 for a
   subject `string | null` apply, with `undefined` in the place
   of `null`: the selection, fall-through, the duplicate label
   check, the narrowed type in each clause, the type after the
   `switch`, and the end of the flow. §428.1 rule 1 changes
   for this type.
3. **The label has the spelling of the subject.** A label
   `null` on a subject with the `undefined` spelling is
   rejected, and a label `undefined` on a subject with the
   `null` spelling is rejected. `tsc` accepts each, and
   JavaScript never selects the clause; the two spellings have
   one representation, so an accepted label selects it. The
   diagnostic names the label that the subject needs.
4. **Other subjects do not change.** A subject `A | undefined`
   of a class and a subject `i32 | undefined` keep the verdict
   of the `null` twin. A string-literal alias has no
   `undefined` twin (§455).
5. **Class index signature.** The value type of a class index
   signature can hold the `undefined` spelling where the `null`
   twin is legal. The `get` result and the `set` value have the
   same type with the same spelling (§58). A read, a write, a
   compound write, and a logical assignment through the
   signature are those of the `null` twin. A class that crosses
   the host boundary keeps the rule of §455 for the boundary.
6. **No tier changes.** The checker erases the spelling before
   the HIR. The emitted C of each program that checked at the
   pin is equal to the pin.

### 460.2 Acceptance

- Accept entry `a648-undefined-logical-assignment-and-switch`,
  `js-comparable`. It has rule 1 for a local, an element, a
  field, and a module variable with each operator, and a use
  of the narrowed place after it. It has rule 2 with the
  `undefined` label first, last, and after `default`, with
  fall-through, and with a narrowed use of the subject in a
  clause. Each line of the golden comes from a value that the
  program computes.
- Accept entry `a649-undefined-index-signature`, not
  comparable, C10. It has a read of a hit and of an absence, a
  write of a value and of the token, `?.`, `??`, and a logical
  assignment through the signature.
- Reject entries: a label `null` on a subject
  `string | undefined`, and a label `undefined` on a subject
  `string | null`. Each header states what `tsc` does.
- Each accept entry is Red at `ad098f4a`.
- Unit tests: rule 1 for each operator and each place with the
  `null` twin; rule 3 in both directions with the accepted
  label as the control; rule 4; rule 5 with a `get` whose
  spelling differs as the rejected control.
- The three tiers give the goldens of `a648` and `a649`.
- Each new accept of a matrix (position × place or subject ×
  type) checks with `tsc`. Each comparable one is equal to
  `node`.

### 460.3 Open

None at the contract.
