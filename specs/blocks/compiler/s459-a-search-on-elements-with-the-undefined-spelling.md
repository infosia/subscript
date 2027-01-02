<!-- §459 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 459. A search on elements with the `undefined` spelling

*(Added 2027-01-02.)* Origin: §458.3 item 1; backlog item 111.

Problem, measured at `fc3c27eb` with the release CLI, `tsc`, and
`node`. `g(n)` has the result `A | undefined`.

| Form | `fc3c27eb` | `tsc` | `node` |
|---|---|---|---|
| `m.get("a")` on a `Map<string, A \| undefined>` | S014 | accepts | runs |
| `xs.find(f)` and `xs.findLast(f)` on an `(A \| undefined)[]` | S014 | accepts | runs |
| the same on `string \| undefined` and on a `@ValueType` class `V \| undefined` | S014 | accepts | runs |
| `first<T>(xs: T[]): T \| undefined` with `xs.find`, for `T = A \| undefined` | S014 | accepts | runs |
| `xs.pop()`, `xs.shift()`, `xs.at(-1)`, `m.getOr(k, d)` on the same types | accepts, equal to `node` | accepts | runs |

The text of the S014 says that the result needs both `null` and
`undefined` (§195.5 rule 3). That is true for a `null` element.
For an element with the `undefined` spelling the lib result is
`A | undefined | undefined`, which is `A | undefined`. JavaScript
gives `undefined` for a miss and for a stored absence, so one
state is the correct result.

### 459.1 Rules

1. **The result is the element type.** `Map.get` on a map whose
   value type has the `undefined` spelling at its top level has
   the value type as its result. `find` and `findLast` on an
   array whose element type has that spelling have the element
   type as their result. No new representation: the result of a
   miss and a stored absence are the same value, as `pop` and
   `at` give at the pin.
2. **Each builtin with a declared result `X | undefined`
   follows rule 1.** The table of §195.5 rule 2 is the list. A
   member of the table that is rejected on an element with the
   `undefined` spelling, with the reason of §195.5 rule 3, is
   accepted. The coding agent lists each member of the table
   with its verdict at the pin and after the change.
3. **A generic instance follows rule 1.** The result
   `T | undefined` of a search on `T[]` or on `Map<K, T>` is
   the binding, if the binding has the `undefined` spelling
   (§457.1 rule 1).
4. **The `null` spelling stays S014** (§195.5 rule 3): the
   result needs two spellings. The diagnostic shows one more
   correction: the `undefined` spelling of the element type.
5. **Each other rule stays.** `i32 | undefined` is S011. A
   search on an array of a `@ValueType` class `V[]` keeps its
   verdict. A `Map` as the subject of `for…of` and a held
   `values()` view keep their S014.
6. **No accepted program of the pin changes.** The emitted C of
   each accept entry is equal to the pin.

### 459.2 Acceptance

- Accept entry `a647-search-undefined-element`, `js-comparable`.
  It has `Map.get`, `find`, and `findLast` on a class, a
  `string`, and a `@ValueType` class with the spelling; a hit,
  a miss, and a stored absence for each; a narrowed use of the
  result, `?.`, and `??`; the generic forms of rule 3. Each
  line of the golden comes from a value that the program
  computes.
- `r435` stays S014; its text has the correction of rule 4.
- Unit tests: rule 1 for each member with the `null` twin as
  the rejected control; rule 3; rule 4 text; the table of rule
  2 against the declared results.
- The three tiers give the golden of `a647`.
- Each new accept of a matrix (member × element type × use)
  checks with `tsc` and is equal to `node`.

### 459.3 Open

None at the contract.
