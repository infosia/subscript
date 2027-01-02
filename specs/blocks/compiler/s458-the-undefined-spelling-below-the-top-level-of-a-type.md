<!-- §458 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 458. The `undefined` spelling below the top level of a type

*(Added 2027-01-02.)* Origin: backlog item 111; §457.3 item 1;
`specs/tracking/m115-the-undefined-spelling-below-the-top-level-of-a-type.md`.
Owner decision of 2027-01-02: §195.1 rules 5 and 6 go, with a
rule for each operation where JavaScript gives `undefined` a
behaviour that `null` does not have.

Problem, measured at `5aa8255c` with the release CLI and `tsc`.
`g()` has the result `A | undefined`. The `null` twin of each
form checks. `tsc` accepts each form.

| Form | `5aa8255c` |
|---|---|
| `const a = id(g());`, `new Box(g())` | S012 |
| `const xs = [g()];` | S012 |
| `const f = () => g();`, `ks.map((k: i32) => g())` | S012 |
| `id<A \| undefined>(g())`, `new Box<A \| undefined>(g())` | S012 |
| `const xs: (A \| undefined)[] = [g()];`, `Map<string, A \| undefined>` | S012 |
| `(a: A \| undefined): boolean => a === undefined`, `(): A \| undefined => g()` | S012 |
| a function type with such a parameter or result | S012 |
| `const f = pick;` for a function with the result `A \| undefined` | S100 |
| `[undefined]` and `xs.push(undefined)` for `xs: (A \| undefined)[]` | S012 |

The rules protect no representation: the two spellings have one
(§195.1 rule 1). They protect two outputs (M115):
`JSON.stringify` of an absent value of the `undefined` spelling
gives `undefined` in JavaScript, not a string, and `sort` puts
each `undefined` element last with no call of the comparator.

### 458.1 Rules

1. **The positions.** The type `T | undefined` is legal in each
   position of a type where `T | null` is legal, for each `T`
   of §195.1 rule 1 and for a value class. This includes a type
   that inference builds, a type argument, an array element, a
   `Map` value, a function type, a lambda parameter, an arrow
   result, a type alias, `Promise<T | undefined>`, and a
   generator result. §195.1 rules 5 and 6 do not apply.
2. **The function value.** A function or a method whose result
   or parameter has the type is a value, as its `null` twin is.
3. These rules do not change: a type with the two spellings
   (S011, §195.1 rule 3); a string-literal alias (§407); an
   optional parameter with a written `| undefined` (§416); a
   default parameter whose type has the spelling, for a written
   type and for an instance of a generic; JSON of a class with
   such a field, for a written field and for an instance of a
   generic class (§455); a member of a descriptor class (§441,
   §442); a `Map` key and a `Set` element; `Map.get` and `find`
   on a nullable value (§195.5); a host boundary and a Worker
   message.
4. **JSON.** `JSON.stringify(v)` is S012 if the type of `v` has
   the `undefined` spelling at its top level. This holds in an
   instance of a generic. The text names the result `undefined`
   of JavaScript and shows a test of the absence first.
   `JSON.parse<T>` with such a `T` is S012. A type that holds
   the spelling below its top level has the JSON form of its
   `null` twin: JavaScript writes `null` for an absent array
   element.
5. **`sort`.** `sort` on an array whose element type has the
   `undefined` spelling is S014. The text names the cause:
   JavaScript puts each `undefined` element last and does not
   call the comparator for it. It shows `filter` of the
   absence first, or the `null` spelling.
6. **Each other operation.** A builtin operation where
   JavaScript gives `undefined` a behaviour that `null` does
   not have is rejected for a type with the spelling, with a
   text that names the cause. The matrix of the acceptance is
   the check of this rule.
7. **The token.** The `undefined` token is a value in each
   position that gives it a contextual type `T | undefined`: an
   array literal element and an argument of a builtin method,
   in addition to the positions of §450 and §455.
8. No program that the pin accepts changes its verdict, its
   output, or its emitted C. The change is at check time and in
   the HIR type visitor; no HIR value, LIR, tier, or runtime
   changes.

### 458.2 Acceptance

- Accept entry `a646-undefined-below-the-top-level`,
  `js-comparable`. It has each row of the problem table, the
  two token positions, a value class element, a nested array,
  `JSON.stringify` of an array with an absent element, and a
  type alias. Each line of the golden comes from a value that
  the program computes, for a present and for an absent value.
- Reject entry `r663-json-undefined-call` stays S012 at each
  JSON call, with the text of rule 4.
- Reject entry `r772-sort-undefined-element`: `sort` with a
  comparator on `(A | undefined)[]` is S014; `tsc` accepts.
- Reject entry `r773-json-undefined-generic-instance`:
  `show(g())` for
  `show<T>(a: T): string { return JSON.stringify(a); }` is S012;
  `tsc` accepts.
- The reject entries `r429`, `r430`, `r431`, `r432`, `r743`, and
  `r765` go: each is accepted. `a646` has the form of each.
  `r765` is the function value of a function with a required
  parameter of the type (§455.1; rule 2). Each other reject
  entry that rules 1, 2, and 7 make accepted goes in the same
  way, if `tsc` accepts it and its output equals `node`.
- A matrix, the check of rule 6. Its operation axis is each
  method and function of the prelude that takes or gives a
  value of an element type, a value type, or a type parameter
  (array, `Map`, `Set`, string, `JSON`, `Promise`, generator,
  and each other builtin class), derived from the prelude and
  not from a list. Each operation runs on a value with an
  absent element of the `undefined` spelling and on its `null`
  twin, with a comparator or a callback that makes the place
  of the absent element visible. Each accepted program equals
  `node`. Each difference is a rule of this section or a
  rejection of rule 3.
- The matrix of M115 (6,804 programs): no accepted program that
  `tsc` rejects, no accepted program that differs from `node`.
- Unit tests: each position of rule 1 with its control (a type
  of two spellings stays S011); rule 4 and rule 5 with the
  `null` twin as the control; rule 7.
- Rule 8: the emitted C of each accept entry of the pin is
  equal to the pin.
- The three tiers give the golden of `a646`.
- `check` of the corpus costs the same as at the pin, inside the
  noise of the measurement.

### 458.3 Open

1. `Map.get` with the value type `A | undefined` and `find` on
   an `(A | undefined)[]` are S014. JavaScript gives `undefined`
   for a miss and for a stored absence, so the `undefined` twin
   needs one state.
2. A `Set` of an element with the spelling is S014, as the
   `null` twin is.
