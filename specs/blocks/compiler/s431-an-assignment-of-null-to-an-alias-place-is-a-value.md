<!-- §431 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 431. An assignment of `null` to an alias place is a value

*(Added 2026-12-28.)* Origin: the second Phase Review of §429;
backlog item 80.

Problem, measured at `8440f2cb` with the release CLI, with
`type A = "x" | "y";` and `p`, `q` of type `A | null`. Each
program checks under `tsc`; `node` 24.22.1 gives the second
column.

| Form | subscript | `node` |
|---|---|---|
| `q = p = null;` | internal error | both null |
| `const q: A \| null = (p = null);` | internal error | both null |
| `d.f = d.g = null;` (two fields) | internal error | both null |
| `s(p = null)` for a parameter `A \| null` | internal error | null |
| `return p = null;` with the result `A \| null` | internal error | null |
| `[s(p = null)]` | internal error | null |
| `q = p = c ? "y" : null;` | runs | equal |
| `q = (p ??= null);` | runs | equal |

The text is "internal error: a `null` reaches a string-literal
alias place with no reserved discriminant (compiler.md §407
rule 10)". The same forms with a class type `C | null` and with
`string | null` run.

The mapping of §407 rule 10 gives a `null` literal the type of
its place (`type_nulls_in_node`,
`compiler/src/hir/nullable_alias.rs`): the operand of an
equality, an arm of a conditional, the value of an assignment,
and a default. An assignment expression `p = null` has the type
`null` itself, because the checker gives an assignment the type
of the value it stores. When that expression is the value of
another place, the mapping finds an expression of the type
`null` that is not a literal, and the total check reports it.
The total check did its work: the program does not get a wrong
value.

A second problem has the opposite direction, measured at the
pin: `t = p = null` with `t: C | null` (a class) and
`p: A | null`. The pin checks it and runs it; `t` then holds the
reserved discriminant of `A` (-1) as a pointer, `t === null` is
false, and a read of a field of `t` stops the process. `node`
gives null. The same holds for an outer place of the type
`string | null`. The differential gate cannot see it, because
the three tiers get the same mapped form.

### 431.1 Rules

1. **An expression of the type `null` that reaches an alias
   place takes the type of the place.** The mapping follows the
   operands that carry the value of an expression: the value of
   an assignment, each arm of a conditional, the right operand
   of a comma if the subset has one, a parenthesis, and each
   other kind that can have the type `null` and is not the
   literal (the round lists each kind of expression that the
   checker can give the type `null`, from the code). The
   literal at the end of the chain becomes the reserved
   discriminant, and each expression on the chain gets the alias
   type.
2. **The value of `p = null` has the type `null`.** It converts
   to each nullable alias place, of the alias of `p` or of
   another alias, as `tsc` and `node` have it: with
   `q: B | null`, `q = p = null` stores the null of `A` to `p`
   and the null of `B` to `q`. Two aliases can have two
   different reserved discriminants (a wire-mapped alias, §407
   rule 9), so the mapping gives the outer place its own
   discriminant and does not copy the inner one. A value of the
   type `A | null` does not convert to `B | null`, as today.
3. **An expression of the type `null` has no representation of
   its own.** A consumer of such an expression that is not the
   literal gets the null of the consumer: the reserved
   discriminant of its alias for an alias place, and the null
   pointer for a class, a string, an array, a function, and
   each other nullable type. So the value of `p = null` with
   `p: A | null`, read by a place that is not of the alias `A`,
   is "evaluate the assignment once, then the null of the
   reader". A reader of the same alias can copy the value. The
   rule holds for each position that reads a value: an
   assignment, an initializer, a field, an argument, a `return`,
   a lambda result (declared or inferred), an array literal, an
   element store, a method argument such as `push`, a
   conditional arm, and an operand of `===` and `!==`.
4. **Two total checks, each at the build.** Before the erasure,
   the mapping reports a `null` that reaches an alias place by
   a kind that rule 1 does not list, as today. And it reports a
   value with the representation of an alias (a place of an
   alias, or an assignment to one) that a reader of another
   representation takes: after the mapping, an alias value
   flows only to a place of the same alias, or through a
   conversion that the contract names (alias to `string`,
   §43). The second check derives the reader type from the
   position and the value type from the expression, so the two
   facts are separate.
5. **No other result changes.** The forms that run today keep
   their output, and the emitted C of each existing accept entry
   is byte-equal.

### 431.2 Acceptance

1. An accept entry, `js-comparable`, in the three tiers, Red at
   the pin `8440f2cb` (the internal error): each row of the
   table, with a plain and a wire-mapped alias, a local, a
   field, a static field, a module variable, a parameter, and a
   chain of three places; a conditional whose two arms are
   `null`; a chain through a lambda result.
2. A test derives the kinds from the checker: for each kind of
   expression that can have the type `null` and is not the
   literal, one program where it reaches an alias place; each
   checks and runs with the output of `node`, or the test states
   why the kind cannot reach an alias place.
3. A control for rule 3: a HIR built by the test with a `null`
   that reaches an alias place by a kind that the mapping does
   not follow gets the internal diagnostic.
4. An accept entry, `js-comparable`, Red at the pin by a wrong
   value or a stopped build: the forms of rule 3 with an outer
   place of a class, a `string`, an array, and the type `null`,
   and with two different aliases (one of them wire-mapped), in
   each reading position of rule 3. After each chain the entry
   reads each place and prints it.
5. A control for the second check of rule 4: a HIR built by the
   test where an alias value flows to a class place gets the
   internal diagnostic.
6. A producer with a side effect (a call that prints) is in each
   test group, so that a mapping that drops the evaluation
   fails.
7. `tools/gate.sh full`: exit 0.
