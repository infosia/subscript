<!-- §428 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 428. A `switch` takes a nullable discriminant

*(Added 2026-12-28.)* Origin: backlog item 70 (§407.5 item 3),
and the owner decision of 2026-12-28 on the scope of that item:
the `switch` and the JSON positions go ahead; the nested
positions start with a measurement round; a field of a
`@ValueType` class, a boundary position, `Enum | null`, and
`find` on `A[]` stay as they are.

Problem, measured at `a65f7646` with the release CLI, with
`type A = "x" | "y";`.

1. **A `switch` on `A | null` is S100.**
   `switch (a) { case null: return "n"; case "x": return "X";
   case "y": return "Y"; }` gives "switch discriminants are
   integers, enums, strings, or string-literal union aliases; got
   `A | null`". A `switch` on `string | null` gives the same text.
2. **The parts are legal.** `a === null`, `a === "x"`, and
   `c === "x"` for `c: string | null` check and run; a null
   operand compares not equal to a member. A `switch` on `A` and
   on `string` is legal (§41).
3. **`tsc` 5.9.2 on the forms of the rules** (measured, `strict`,
   with the prelude). It accepts each form of item 1. Inside a
   clause of a member label, the discriminant has the member
   type, with no null. Inside `default`, with a `case null`
   clause that does not fall through, the discriminant has no
   null: `default: return a` checks for a `string` result. A
   `default` with no `case null` keeps the null: `c.length` is
   TS18047. A `case null` clause that falls through into
   `case "x"` keeps the null in that clause (TS2322). A `switch`
   with a `case null` and a case for each member, where each
   clause returns, ends the flow. After a `switch` whose null
   clause is `break`, the discriminant is `null` (TS2322 for a
   `string` result). It accepts `case null` for a discriminant of
   type `A` and of type `string`, and a second `case null`.
4. **`node` 24.22.1** takes the null clause for a null
   discriminant, and `default` for a null discriminant with no
   `case null`.

The null of an alias is its reserved discriminant (§407 rule 9),
so a `case null` of an alias is one more integer case. The null
of a string is the null reference, and a string `switch` is a
chain of comparisons.

### 428.1 Rules

1. **The discriminant.** A `switch` discriminant can have the
   type `A | null` of a string-literal alias `A`, or
   `string | null`. Each other nullable type keeps its rejection.
   The absence is `null`: `A | undefined` and
   `string | undefined` (an optional parameter, a `Map.get`
   result) keep their rejection.
   *(Amended 2027-01-02, §460 rule 2: a discriminant
   `string | undefined` is legal, with the label `undefined`.)*
2. **`case null`.** The label `null` is legal if the type of the
   discriminant is one of rule 1. A `switch` on `T | null` of a
   type parameter `T` checks with no `case null`; its
   `case null` is rejected, and the text names the type
   parameter. A discriminant that is rejected gives no second
   diagnostic for its `case null`. A `case null` for a
   discriminant with no null stays rejected, with the reason of
   `x === null` for such an operand (C7). A second `case null`
   takes the rule of a duplicate label of the discriminant kind
   (§41 for an alias).
3. **Other labels.** The labels of a `switch` on `A | null` take
   the rules of a `switch` on `A` (§41): each is a member, and no
   member repeats. The labels of a `switch` on `string | null`
   take the rules of a `switch` on `string`. A label of a
   `switch` on a nullable discriminant is `null`, or it has a
   type with no null: a label of type `string | null`,
   `string | undefined`, or `A | null` is rejected at the label.
   The text names the type of the label and the fix. Such a
   label on a `switch` on `A` or on `string` keeps its rule
   (§321).
4. **The selection.** A null discriminant selects the
   `case null` clause. With no `case null`, it selects `default`,
   or no clause. A null discriminant never equals a member or a
   string label. Fall-through and `break` keep their rules.
5. **Narrowing inside the `switch`.** If the discriminant is a
   place that a null test can narrow (§159, §162), then:
   - in a clause whose labels are all not `null`, and that no
     clause with a `null` label falls into, the place has no
     null;
   - in `default`, if the `switch` has a `case null` clause and
     no clause with a `null` label falls into `default`, the
     place has no null;
   - in each other clause the place keeps its type.
   The fact ends where a null fact of an `if` ends (a store, a
   call that can write the place). A label is evaluated before
   its clause is entered, and `default` is entered after each
   label. So a clause gets the fact only if no label that is
   evaluated before the clause is entered can end the fact: no
   such label holds a call, a `new`, an assignment, an
   increment, a decrement, an `await`, or a `yield`. The fact
   of a clause ends at the end of the clause.
6. **After the `switch`.** The place keeps the type it had before
   the `switch`, joined with the stores of the clauses, as for a
   `switch` today, with one difference: a non-null fact of the
   discriminant place does not hold after the `switch`, also
   if each clause stores a value with no null to the place. A
   fact has a key and no origin (`NarrowingFact`), so the join
   after the clauses cannot tell the fact of a clause from the
   fact of a store. `tsc` narrows more there (item 3); §428.4
   names the difference.
7. **The end of the flow** (§42). A `switch` on `A | null` with
   no `default` ends the return flow if it has a `case null`, a
   case for each member, and each clause diverges. With no
   `case null` it does not end the flow, and the missing-member
   rule of §41 applies to the members only. A `switch` on
   `string | null` ends the flow by the rules of a `switch` on
   `string`. One function answers whether each value of
   the discriminant has a label, and each analysis that needs
   the answer reads it: the return flow, the definite
   assignment of a local, and the fall-through of the last
   clause.
8. **Lowering.** A `case null` of an alias is the reserved
   discriminant of the alias (§407 rule 10): the LIR holds no
   nullable alias type. A `case null` of a string is a null
   test, and each string label compares after a null test, so no
   tier reads a null string. The three tiers agree.
9. **The form of a `switch` that a null can leave.** The LIR
   lowering reads an alias `switch` with no `default` as a
   `switch` that covers each value: a value with no label
   reaches `Unreachable` (`lower_switch`). The mapping of §407 rule 10
   erases the null from the type of the discriminant, so the
   lowering cannot read that a null can arrive. So the HIR keeps
   this rule: **a `switch` on an alias with no `default` has a
   label for each value that can arrive.** For a `switch` on
   `A | null` with no `default` and no `case null`, the checker
   adds a last `default` clause with an empty body at the
   position of the statement; a null discriminant then leaves
   the `switch`. The mapping pass reads the type before it
   erases it, and it reports an internal diagnostic at the build
   for a `switch` on `A | null` that has no `default` and no
   `null` label. `Stmt::Switch` gets no field. The lowering
   (`lower_switch`, `codegen/src/lir/switch.rs`) keeps its rule
   for a `switch` with no `default`, and it reads the answer of
   rule 7; it adds the null test of rule 8.
10. **Text.** The S100 of rule 1 for another type keeps its text.
   The rejection of `case null` for a discriminant with no null
   names the type and states that only a nullable type has a
   null value.

### 428.2 Amendments

- §41 and §42: the discriminant kinds and the end of the flow,
  by rules 1 and 7.
- §407 rule 6 and §407.5 item 3: a `switch` on `A | null` is
  legal. Item 3 closes.
- The entry of `compiler/src/check/rejection_targets.txt` with
  the id `s407-switch` no longer rejects; it goes, or it takes
  another type that rule 1 keeps rejected.

### 428.3 Acceptance

1. Red at the pin `a65f7646`: each accept entry below gives S100.
2. An accept entry, `js-comparable`, in the three tiers, for
   `A | null`: a `case null` first, in the middle, and last; a
   `switch` with no `case null` and a null discriminant (to
   `default`, and to no clause); fall-through from `case null`
   into a member clause; a clause that reads the place as `A`
   (rule 5, a member clause and `default`); a `switch` with each
   member and `case null` and no `return` after it (rule 7); a
   discriminant that is a field read and one that is a call
   result; a wire-mapped alias (§52).
3. An accept entry, `js-comparable`, in the three tiers, for
   `string | null`: the same forms that apply, with a
   `default: return c` that needs the string type, and a string
   that a concatenation makes at run time.
4. Reject entries: `case null` for a discriminant of type `A`
   and of type `string` (the header states that `tsc` accepts,
   measured); a read of the place as `A` in `default` with no
   `case null`; a read as `A` in a clause that a `case null`
   falls into; a missing member with a `case null` present; a
   duplicate `case null`; a `switch` on `C | null` of a class.
5. `tsc` and `node` results of each entry are measured and in
   the headers.
6. `tools/gate.sh full`: exit 0.

### 428.4 Not in this section

- Narrowing after the `switch` from a null clause that diverges
  (`tsc` gives the member type after `switch (a) { case null:
  return … }`). The form with a null test before the `switch`
  has it.
- A fact after the `switch` from a store in each clause
  (rule 6): `switch (a) { case null: a = "x"; break; default:
  a = "y"; break; }` leaves `a` with the type `A | null`.
  `tsc` gives `A`. A null test after the `switch` gives the
  type.
- A `switch` on `C | null`, `V | null`, and on an optional
  parameter with `case undefined`.
- JSON positions of an alias: the next section.

### 428.5 Open

1. A `switch` on `A | null` with a `case null`, a literal label
   for each member, and one more label that is a run-time string
   (§321) ends the return flow and the definite assignment.
   `tsc` rejects the function (TS2366, TS2454). The selection is
   correct and the output equals `node`. On a `switch` on `A`
   the checker rejects the shape, because the run-time label
   rewrites the discriminant. The answer of rule 7 must be false
   for the two analyses if a label has the type `string`. 7 of
   1,200 generated programs have the shape.
2. The fix text of a nullable label (rule 3) names the absence
   test. For an alias label on an alias discriminant the label
   needs `as string` too (`r674` with the test added gives the
   member-label S100).
3. `function f<T extends A>(v: T | null)` with a `case null` and
   each member does not end the flow: two callers of the answer
   of rule 7 pass the type before the apparent type. The
   rejection is safe.
4. A local of the type `null` as a label is rejected ("the case
   label expects `string`, got `null`"); `node` selects the
   clause.
5. The S100 of a `case null` on `T | null` has the help block of
   the discriminant kind (`switch(true)`); it does not show the
   null test before the `switch`, which checks.
6. The S100 of a discriminant with the `undefined` absence has
   the text of the pin, which states "a null test first" for
   `A | undefined`.
7. Not run by a reviewer: the interpreter beyond `a570` and
   `a571`, the reload path, a `switch` inside a `using` scope.

### 428.6 Phase Review

Four rounds of the coding agent that changed the tree, and three
reviews by reviewers with no context, each against the pin CLI
and `node`.

| Review | Tree | CRITICAL | MAJOR | MINOR |
|---|---|---|---|---|
| 1 | round 2 | 1 | 0 | 6 |
| 2 | round 3 | 0 | 1 | 4 |
| 3 | round 4 | 0 | 0 | 4 |

- Round 1 stopped with a report: the erased `Stmt::Switch` did
  not carry that a null can arrive. Rule 9 is the answer.
- Review 1, CRITICAL: the new code matched `Nullable(_, _)` with
  no test of the absence, so a `switch` on `A | undefined` and
  on a `Map.get` result ran the wrong clause. Round 3 made one
  function for the type of rule 1. Review 1 also gave the
  nullable label (rule 3), the label that ends the fact
  (rule 5), and the fact after the `switch` (rule 6).
- Round 3 stopped one time with a report: a fact has no origin,
  so the join cannot keep a store fact and drop a clause fact.
  Rule 6 states the result, and §428.4 names the difference from
  `tsc`.
- Review 2, MAJOR: the definite assignment had its own answer
  for "each value has a label". Round 4 made one function
  (rule 7).
- Review 3: §428.5 items 1 to 3 and 5; rule 9 named the old
  file (fixed in this commit).

Measured by the reviews: about 7,800 generated programs. Each
accepted program with a nullable discriminant equals `node`
(972 of 1,060 in review 2, 305 of 1,200 in review 3). The
emitted C of 256 programs that the pin accepts is byte-equal to
the pin. 44 programs built with the ship tier equal the dev
tier. Of 700 programs with a plain discriminant, 5 differ from
the pin: the pin rejected a `switch` on a wire-mapped alias that
assigns a local in each clause, because the definite assignment
compared the member index with the wire value; the one answer
of rule 7 accepts them, and `node` and `tsc` agree.

Gate, on the tree of round 4: `gate full 8a3c1958… dirty:52
debug 4762/0/10 release 4739/0/10 skips 2/0 clippy 5/10/12
goldens-moved 0 exit 0`. The Linux and Windows gates did not
run.

Red at the pin: `a570` and `a571` give S100 at 12:11.

Found by review 1 and not part of this section: an optional
parameter of an alias type (`a?: A`, §406) does not show its
absence. `function f(a?: A): string { if (a === undefined) {
return "U"; } return a; }` prints `x` for `f()` at the pin
`a65f7646`; `node` prints `U`. The backlog holds it in group 1.
