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
5. **A local with no initializer captures nothing.** The capture
   analysis gives a declared local with no value the answer "no
   capture", as it gives a local with an initializer of a
   lambda with no capture. So `let f: () => i32; if (b) f =
   (): i32 => 1; else f = (): i32 => 2; return f;` checks (the
   pin: S009 "value `f` may capture at return"). A store of a
   lambda that captures `this` to that local stays S009. The
   mapping of rule 3 makes locals with no value, so the rule is
   needed here; it holds for each program.
6. **No other result changes.** The forms that run today keep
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

### 431.3 The form

The decision "the reader supplies its own null" is one function,
`null_needs_reader` (`compiler/src/hir/nullable_alias.rs`): it
walks the value chain of a `null`-typed expression that is not
the literal, and answers yes if a store or a wrapper on the
chain has another representation class than the reader, or if
the chain holds a `Seq`. The classes are: an alias (with its
id), a function, the type `null`, a pointer, and "no null form".
The `match` over `Type` names each variant and has no default
arm.

The checker records the reader of a `null`-typed value in a
`Cast` to the reader type (`Checker::place_value`). The mapping
builds "evaluate once, then the null of the reader" as a `Seq`.

### 431.4 Open

1. The representation classes are a list of this function. The
   lowering has its own (`Emitter::ctype`, the function pair).
   A later section that adds a nullable type with a new
   representation must add its class here; the `match` with no
   default arm reports a new variant of `Type` at the build,
   and does not report a new representation of a variant that
   exists. One classification that the lowering and this
   function share closes that.
2. The second check of rule 4 reads the reader types of user
   functions, methods, fields, returns, literals, and six array
   operations. For a `Map`, a foreign, a standard, and a worker
   call it has no reader list; the checker records the reader
   first, and the LIR guard ("alias discriminant cast to a
   pointer", no source position) is behind it. No source
   program reached the guard in 11,500 generated programs.
3. The LIR guard reads the `Cast` instruction only, and its
   result list omits `Type::Null` and `Type::Str`.
4. `const a = [p = null];` (an array literal with no annotation;
   the type is `null[]`) gives the rule 4 internal diagnostic.
   The pin accepts it, and `a[0] === null` is false there.
   Contrived.
5. A conditional with two `null` arms on the pre-§431 surface
   emits other C than the pin (18 of 708 generated programs),
   with equal output. No existing entry has the form.
6. Not run by a reviewer: the interpreter on generated programs,
   a mirror program with a host, a program of two files, a
   worker.

### 431.5 Phase Review

Four rounds of the coding agent and three reviews, each by a
reviewer with no context, against the pin CLI, `node`, and
`tsc`.

| Review | CRITICAL | MAJOR | MINOR | Main finding |
|---|---|---|---|---|
| 1 (round 1) | 1 | 1 | 6 | `t = p = null` with a class place `t` stores the discriminant of `A` as a pointer; two different aliases |
| 2 (rounds 1 and 2) | 0 | 1 | 7 | a chain with a function place beside a pointer place stops the build |
| 3 (rounds 1 to 3) | 0 | 0 | 5 | the capture change of rule 5 had no entry; the default arm of the `match` |

- The first form of the contract named one direction only (a
  `null` that reaches an alias place). The wrong value of
  review 1 is the other direction, and the two-place form of it
  is wrong at the pin: the pin stores -1 to `t` in
  `t = p = null`, `t === null` is false, and a field read of
  `t` stops the process. Round 1 made the longer chains
  reachable. Rules 2, 3, and 4 have the corrected text.
- The decision of round 2 read the outermost target only. Round
  3 reads the whole chain (§431.3).
- Review 3 ran 6,099 programs and found no mismatch, no stopped
  run, and no internal error: 4,710 check and equal `node`;
  1,389 are rejections that the pin gives too. On the same
  programs the pin gives more than 1,900 internal errors, 72
  stopped runs, and one wrong value. 84 programs in the ship
  tier equal `node`. Each producer, index, receiver, getter,
  and setter with a side effect runs once, in the order of
  `node`.
- The coding agent ran 6,048 chains of 2, 3, and 4 places over
  ten place types: no difference from `node`.
- The representation list is total for the present surface: the
  checker rejects `T | null` for a number, `boolean`, an enum,
  `Date`, `RegExp`, `Promise`, a generator, and a tuple.
- Round 4 changed entries, the `match` of §431.3 (the emitted C
  of `a576` to `a578` is byte-equal before and after), and no
  other library code. No review read round 4.

Gate, on the tree of round 4: `gate full fd33479d… dirty:25
debug 4774/0/10 release 4751/0/10 skips 2/0 clippy 5/10/12
goldens-moved 0 exit 0`. The gates of rounds 2 and 3 passed too,
and did not see the finding of review 2: the differential gate
compares three tiers that share the mapping. The Linux and
Windows gates did not run.

Red at the pin `8440f2cb`: `a576`, `a577`, `a578` (the internal
error of §407 rule 10; it stops the whole file, so the
wrong-value forms of `a577` are not Red one by one; the measured
wrong value of the pin is in §431 above), `a579` (S009).
`r682` to `r684` are controls and are not Red.

Existing files: `check` and `run` of 1,441 files equal the pin;
the emitted C of 529 accept entries is byte-equal.

Found by the reviews and not part of this section; the backlog
holds each:

- `"xay".replace(a, a)` and `"xay".split(a)` with `a: A` check,
  and the build stops ("arg 2 has type i32, expected i64"), at
  the pin too.
- `c = q = b ? null : null` with `c: C | null`, `q: A | null`
  is S100 "got `A | null`"; `tsc` accepts.
- `o1(null)` for `o1(v?: A)` checks; `tsc` gives TS2345.
- `function q<X extends A>(x: X): X | null { let l: X | null =
  x; l = null; return l; }` is S100; `tsc` accepts.
- `p = null; const t: C | null = p;` is rejected (`tsc` narrows
  `p` to `null`).

