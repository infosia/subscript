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
   default parameter whose type has the spelling at its top
   level, for a written type, for a type that comes from the
   initializer, and for an instance of a generic; JSON of a class with
   such a field, for a written field and for an instance of a
   generic class (§455); a member of a descriptor class (§441,
   §442); a `Map` key and a `Set` element; `Map.get` and `find`
   on a nullable value (§195.5); a host boundary and a Worker
   message.
4. **JSON.** `JSON.stringify(v)` is S012 if the type of `v` has
   the `undefined` spelling at its top level. This holds in an
   instance of a generic. The text names the result `undefined`
   of JavaScript and shows a test of the absence first.
   A type that holds the spelling below its top level has the
   `JSON.stringify` form of its `null` twin: JavaScript writes
   `null` for an absent array element.
4a. **`JSON.parse`.** `JSON.parse` is S012 if its target type
   holds the `undefined` spelling at its top level or below
   it: a `null` of the text is `null` in JavaScript, never
   `undefined`. This holds for a type argument, for a target
   that comes from the context in each position, for a field
   of a target class, and in an instance of a generic. The
   text names the cause and shows the `null` spelling.
5. **`sort`.** `sort` on an array whose element type has the
   `undefined` spelling at its top level is S014. An element
   type that holds the spelling below its top level sorts as
   its `null` twin does. The text names the cause:
   JavaScript puts each `undefined` element last and does not
   call the comparator for it. It shows the `null` spelling.
   A `filter` of the absence keeps the element type, so it is
   no correction.
6. **Each other operation.** A builtin operation where
   JavaScript gives `undefined` a behaviour that `null` does
   not have is rejected for a type with the spelling, with a
   text that names the cause. The matrix of the acceptance is
   the check of this rule.
7. **The token.** The `undefined` token is a value in each
   position that gives it a contextual type `T | undefined`: an
   array literal element, with and without a spread in the
   literal, an argument of a builtin method, the right side of
   an assignment to a setter, and the operand of `yield` in a
   generator that yields the type, in addition to the positions
   of §450 and §455.
8. No program that the pin accepts changes its verdict, its
   output, or its emitted C, with two exceptions. Each is a
   form that the pin accepts with an output that differs from
   `node`, and each is S012 now.
   - A default parameter with no annotation whose initializer
     has the spelling at its top level (`function d(a =
     gx(3))`): `d(gx(0))` gives the absence where `node` gives
     the default (rule 3).
   - `JSON.parse` with a target `A | undefined` from the
     context (`const a: A | undefined = JSON.parse("null");`,
     and the result of a function with that result type):
     `a === undefined` prints `true` where `node` prints
     `false` (rule 4a). The accept entry `a566` pins the form
     at the pin; it goes.

### 458.2 Acceptance

- Accept entry `a646-undefined-below-the-top-level`,
  `js-comparable`. It has each row of the problem table, the
  two token positions, a value class element, a nested array,
  `JSON.stringify` of an array with an absent element, and a
  type alias. Each line of the golden comes from a value that
  the program computes, for a present and for an absent value.
- Reject entry `r663-json-undefined-call` stays S012 at each
  JSON call, with the text of rule 4.
- Reject entries `r774-json-parse-undefined-element` and
  `r775-default-parameter-undefined-initializer` (S012; `tsc`
  accepts each). Reject entry
  `r776-json-parse-undefined-context`: the forms of `a566`
  (S012; `tsc` accepts). The accept entry `a566` goes.
- Reject entry `r772-sort-undefined-element`: `sort` with a
  comparator on `(A | undefined)[]` is S014; `tsc` accepts.
- Reject entry `r773-json-undefined-generic-instance`:
  `show(g())` for
  `show<T>(a: T): string { return JSON.stringify(a); }` is S012;
  `tsc` accepts.
- The reject entries `r429`, `r430`, `r431`, `r432`, `r434`,
  `r743`, and `r765` go: each is accepted. `a646` has the form of each.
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
   *(Closed by §459.)*
2. A `Set` of an element with the spelling is S014, as the
   `null` twin is.
3. A class index signature with the spelling is S012:
   `[i: i32]: A | undefined`. The `null` twin runs. `tsc`
   accepts. The text names a host boundary and a storage-byte
   operation; the program has neither. Rare.
   *(Closed by §460.)*
4. A member of a descriptor class with the spelling below its
   top level is S012: `xs!: (A | undefined)[]`. The `null` twin
   checks. The pin is equal.
5. `xs[0] &&= undefined` and `y &&= undefined` are S012
   (§455.3). The `null` twins run. *(Closed by §460.)*
6. The correction of rule 4 does not check in a generic:
   in `show<T>(a: T)` the test `a === undefined` is S012,
   because `T` is not a nullable type there. A parameter
   `a: T | undefined` and a test in the caller check.
7. The JSON text for a field of a generic class instance shows
   `v: A | null = null` where the field is written `v: T`. The
   type argument `A | null` at the use is the correction.
8. A generic class with a method that calls `JSON.parse` or
   `JSON.stringify` on a `T` value is rejected for the instance
   `A | undefined`, also when the program does not call the
   method. The diagnostic points to the call in the class.
9. `pop()` and `shift()` on `(A | null)[]` have the result
   `A | null`. `tsc` gives `A | null | undefined`, and rejects
   the result as an argument of an `A | null` parameter. The
   pin is equal.
10. Operations of the inventory with no program in the matrix:
   `WeakMap`, `WeakRef`, `Promise.allSettled`, `Promise.any`,
   `Promise.reject`, `Set.entries`, `AsyncGenerator`, a
   `Worker`, and an `Inbox`. The reviews ran no program on
   them.
11. `r773` and `r774` are S012 at the pin, with the text of the
   position rule. Each is the control of its rule.

### 458.4 Amended sections

- §195.1 rules 5 and 6 go (rule 1). §195.6 rule 2 goes: a
  function with the result `T | undefined` is a value, and a
  function type names the result (rule 2).
- §202.1 rule 7: an alias with a `T | undefined` member is
  legal.
- §240.4 item 3 is closed: a function with that result takes
  the place of a function with the result `void`.
- §455.1 rule 6 goes (rule 2). §455.1 rule 7: `JSON.parse` has
  the S012 of rule 4a. §455.1 rule 8: a lambda parameter, a
  function type, a type argument, a type alias, an arrow
  result, an `async` result, a generator result, an array
  element, a getter, and a setter are legal.
- §457.3 items 1 and 7 are closed.
- C7 names the rules and the entries.

### 458.5 Phase Review

*(Added 2027-01-02.)* Five rounds and three reviews, each
review by a fresh reviewer on the tree against `6a0f0c3e`.

- M115, before the contract: the matrix of the coding agent
  (6,804 programs) found no output that differs from `node`.
  Two probes of the orchestrator did: `JSON.stringify` of an
  absent value, and `sort`. Rules 4, 5, and 6 come from them.
- Round 1: rules 1 to 5, 7, and 8. The first start stopped at
  `r765`, which rule 2 makes accepted; the contract then named
  it. Seven reject entries became accepted; `tsc` accepts each
  and each equals `node`.
- Round 2, rule 6: an inventory of 911 operations from the
  prelude, the standard declarations, and the tables of the
  checker; 152 have programs, and each array, `Map`, `Set`,
  and string operation of the checker tables is one of them.
  5,736 programs: no accepted program where only the
  `undefined` twin differs from `node`. 40 programs equal on
  the ship tier.
- Review 1, on the tree of round 2: CRITICAL 0, MAJOR 5, MINOR
  10. 658 program files. Two wrong outputs that the matrix of
  round 2 did not have: `JSON.parse` to `(A | undefined)[]`,
  where an element test gave `true` and `node` gives `false`;
  and a default parameter with no annotation, where the
  absence did not give the default. Three false rejections:
  `sort` on a nested element type, the token in a literal with
  a spread, and the token at a setter. The review found the
  default parameter form accepted at the pin with the same
  output (rule 8).
- Round 3: the five findings, `yield undefined`, the controls
  of the unit tests, the texts.
- Review 2, on the tree of round 3: CRITICAL 0, MAJOR 2, MINOR
  7. 342 program files. MAJOR 1: `JSON.parse` in a generic
  instance with `T = A | undefined` gave a wrong output. The
  contract of round 3 kept the pin verdict for a target from
  the context (`a566`), and each position that this section
  opens reached that exception. Rule 4a now has no exception,
  and `a566` is the reject entry `r776`. MAJOR 2: the text for
  an element read showed a `null` test for the `undefined`
  spelling.
- Round 4: one walk of the resolved target for rule 4a; the
  texts follow the spelling; each of three diagnostics has the
  block of its operation.
- Review 3, on the tree of round 4: CRITICAL 0, MAJOR 1, MINOR
  10. 239 program files. No escape of rule 4a in about 40
  target sources, no false rejection, no output that differs
  from `node`. 51 accept entries with `JSON.parse` or a default
  parameter: each equal to the pin. MAJOR: a descriptor member
  with the spelling at its top level was S012, and the pin
  accepts it; the check of round 1 read each depth.
- Round 5: the descriptor check reads below the top level only;
  12 descriptor forms equal to the pin; two `unwrap()` calls;
  the texts of the language reference. No review ran on the
  tree of round 5: the probes of the orchestrator and the table
  of the coding agent cover the descriptor forms.
- The two matrices after round 4: no accepted program that
  `tsc` rejects because of this section, no accepted program
  where only the `undefined` twin differs from `node`. Pin
  accepts lost: the two forms of rule 8.
- The corpus after round 5: 1,337 entries with the verdict and
  the output of round 4; the emitted C of 632 accept entries
  of the pin equal to the pin. `a566` is the entry that went.
- `check` of the corpus, median of five after round 1:
  10.943 s at the pin, 10.980 s.
- The LIR snapshot gets 1,194 lines for `a646` and loses none.
- Gates, each on the tree of its round alone:
  round 2 `gate full 6a0f0c3e8cca3034249dfb49c623711dea51fa62 dirty:60 debug 4974/0/10 release 4951/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`;
  round 3 `gate full 6a0f0c3e8cca3034249dfb49c623711dea51fa62 dirty:68 debug 4975/0/10 release 4952/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0`;
  round 4 `gate full 6a0f0c3e8cca3034249dfb49c623711dea51fa62 dirty:76 debug 4979/0/10 release 4956/0/10 skips 2/0 clippy 5/10/12 goldens-moved 2 exit 0`;
  round 5 `gate full 6a0f0c3e8cca3034249dfb49c623711dea51fa62 dirty:76 debug 4980/0/10 release 4957/0/10 skips 2/0 clippy 5/10/12 goldens-moved 2 exit 0`.
- Not measured: the interpreter as a separate run, a Worker
  message, a mirror class from a bound header, a generic from
  another module, the Linux and Windows hosts.
