<!-- §449 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 449. Logical assignment of a nullable value with no false value

*(Added 2026-12-30.)* Origin: backlog item 110; §447.4 item 4.

Problem, measured at `59ab1d86`. `a` is an `A | null`, `h.a` is
a field of that type, `h.xs` is an `i32[] | null`, and `mk`
gives an `A`.

| Statement | Here | `tsc` | `node` |
|---|---|---|---|
| `a ??= mk();` | runs | accepts | same output |
| `a \|\|= mk();` | S100 | accepts | runs |
| `h.a \|\|= mk();` | S100 | accepts | runs |
| `h.xs \|\|= [1];` | S100 | accepts | runs |
| `a &&= mk();` | S100 | accepts | runs |
| `const v: A = (a \|\|= mk());` | S100 | accepts | runs |

§199 rule 3 takes a `boolean` only for `||=` and `&&=`, by C24
row 1. §447 changed that row: a nullable value of a type with
no false value has one false value, its absence. For such a
place, `p ||= v` and `p ??= v` have one meaning.

### 449.1 Rules

1. **For a place `p` of a nullable type with no false value
   (§447 rule 1), `p ||= v` is `p ??= v`.** Each rule of §199
   for `??=` holds: the types of rule 3, the narrowing of
   rule 4, the places of rules 2 and 5. The HIR is the HIR of
   `p ??= v`.
2. **For such a place, `p &&= v` is
   `p !== null ? (p = v) : p`.** For a place with an
   `undefined` absence (`p?: A`, a `Map.get` result), the test
   is `p !== undefined`. `v` checks as the right
   operand of that spelling checks: in `v`, a read of `p` has
   the fact of the test (`xs &&= xs.filter(f)`,
   `h.a &&= mk(h.a.x + 1)`, `t &&= t.next`), and the fact ends
   where it ends in the spelling. `v` must be assignable to
   the type of `p`. The expression has the type of `p`. The
   statement adds no fact for `p`. An earlier fact that `p`
   is present stays after the statement if `v` is not
   nullable, as `tsc` has it
   (`if (a === null) { return; } a &&= mk(a.x); a.x`); the
   spelling as a statement ends that fact. The receiver and the
   index of `p` evaluate once, and `v` evaluates only when the
   assignment runs (§199 rules 1 and 2).
   *(Changed 2026-12-30 after the Phase Review of round 1: the
   rule said that `v` checks as the plain assignment `p = v`
   checks, and a read of `p` in `v` was S011.)*
3. **A type parameter follows §447 rule 1:** the check of the
   definition takes `T | null`, and each instance decides by
   its type argument.
4. **Each other place keeps its verdict and its diagnostic.**
   A `string | null`, an alias, and a place with no absence
   are rejected for `||=` and `&&=` with the text of §199
   rule 6. A numeric optional parameter with no presence fact
   keeps the read diagnostic of §406 rule 4. A `boolean` place stays
   as it is. A defaulted `@Descriptor` member stays rejected
   (§441 rule 1); for a nullable member of a type with no
   false value, the diagnostic of §441 is the one diagnostic,
   and the diagnostic of the operator does not follow.
5. **No tier changes.** The forms are those of `??=` and of
   the conditional of rule 2.

### 449.2 Acceptance

- The five S100 rows of the table run and equal `node`.
- An accept entry, Red at the contract pin, `js-comparable`:
  `||=` and `&&=` for a local, a field, a static field, an
  array element, a parameter, and a `Map.get` result in a
  local; for a class, an array, a `Map`, and a function type;
  in statement position and in value position; a count of the
  evaluations of `v` and of a receiver with an effect; a read
  of `p.x` after `p ||= v` in statement position (rule 4 of
  §199).
- A unit test: `p ||= v` and `p ??= v` give the same HIR for a
  local and for a field, with a control on a different
  operator. `p &&= v` and the spelling of rule 2 give the same
  HIR for a local.
- A test of rule 4 with each diagnostic of the program
  compared against the text in the test: `string | null`, `n?: i32`, an alias, `a: A`, a
  defaulted descriptor member, and `f<string>` for
  `t: T | null`. `r444` keeps its diagnostic.
- A test that `p &&= v` adds no fact: a read of `p.x` after it
  is rejected, with the control `p ||= v`. A test that `v`
  has the fact of the test for a local, a parameter, a field,
  and an optional parameter, each against the spelling of
  rule 2: the same HIR for a local, and the same verdict for
  each; a fact that a call in `v` ends is ended in the two
  forms. The accept entry has these forms.
- `tsc` accepts each program that this section accepts, from a
  run of `tsc`.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entry.
- The rejection tables, witnesses, and the divergence table
  follow, if a row names the form. §199 rule 3 and rule 6 cite
  this section.
- `tools/gate.sh full`: exit 0.

### 449.3 The form in the code

- `check_logical_place` and `check_logical_call_write`
  (`check/expr/logical_assign.rs`) decide on the storage type
  of the place with `nullable_has_no_false_value`.
- `||=` on such a place takes the operator `??=` before each
  later step, so the two have one path.
- `&&=` on such a place builds the null test, takes its facts
  from `narrowing_paths` (the mechanism of a conditional),
  and checks `v` with them. The step that ends the facts of
  `p` and of each path below `p` runs after `v` on each path,
  and the join with the edge that skips `v` follows.

### 449.4 Open

1. `a &&= null; if (a !== null) { a.x }` is accepted; `tsc`
   gives TS2339 on `never`. The spelling is S011 with the
   null fact of the store. The output is right. Contrived.
2. `LOGICAL_ASSIGNMENT` in the language reference says that
   each other type has the diagnostic of the operator. A
   numeric optional parameter and a defaulted `@Descriptor`
   member have their read diagnostic. The text names
   `p !== null` only, and not `p !== undefined`.
3. `other_places_keep_the_complete_logical_assignment_diagnostics`
   compares each message, and not the code, the position, or
   the notes.
4. In `nullable_and_rhs_reads_match_the_conditional`, the row
   of a call that ends the fact has no accepted control of
   the same shape; the review ran the pair: right. The
   `accepted` column is `true` in each row.
5. `a635` has no optional parameter with a read of `p` in
   `v`. The review and the 140 pairs of round 2 ran the form:
   each equals `node`.
6. In value position, a read of `p` after `p &&= v` with a
   `v` that is not nullable is S011 in the two forms; `tsc`
   accepts (§199.3).
7. `s[0] &&= mk(s[0].x + 1)` is S011 in the two forms: an
   array element has no fact.
8. `xs.at(-1)` (§447.4 item 5).

### 449.5 Phase Review

Two jobs of the coding agent and two reviews.

- Round 1: `||=` takes the path of `??=`; `&&=` builds the
  conditional. A matrix of 624 cells (3 operators, 8 place
  kinds, 13 types, 2 positions): 98 cells newly accepted for
  `||=`, 98 for `&&=`, none for `??=`; no accepted cell that
  `tsc` rejects; each rejected cell keeps its complete
  diagnostic. `function_type_variance` had a row that stated
  the rejection of `||=` on a nullable function; rule 1 names
  the form, and the row states the acceptance.
- Review 1 (round 1): CRITICAL 0, MAJOR 1, MINOR 4. About 280
  programs on the pin, the new binary, `tsc`, and `node`.
  MAJOR: a read of `p` in `v` of `p &&= v` was S011
  (`h.a &&= mk(h.a.x + 1)`), and the spelling ran. Rule 2
  stated the spelling and, in its next sentence, the check of
  a plain assignment; the two disagree.
- Round 2: rule 2 as it is now. The 624 cells against round 1:
  no difference. 140 pairs of `&&=` and its spelling with a
  read of `p` in `v`: 12 differ, each an optional parameter
  whose spelling was written with `!== null`; rule 2 names
  `!== undefined` for that absence. Each accepted output
  equals `node`.
- Review 2 (round 2): CRITICAL 0, MAJOR 0, MINOR 5. 315
  programs on the pin, the new binary, `tsc`, and `node`. No
  accepted read of a null value: a read after the statement
  in each place kind, after the value position, in `v` after
  a call, an `await`, a write, or a nested `&&=`, in a loop,
  and after an error in `v` is S011. By reading: no return
  lies between the step that adds the facts and the step that
  ends them. No output differs from `node`. No program that
  ran at the pin is rejected. 11 programs in the ship tier:
  each equals `run`.
- `check` and `run` of 1,534 files against the pin, with the
  complete output compared: `a635` is the one difference.
  `a635` is Red at the pin with 36 diagnostics; dev, ship,
  and `node` give its golden.
- Cost of `check` over `corpus/accept`, one process for each
  file, the median of three: 2.658 s at the pin, 2.680 s
  after round 1. Not measured after round 2.
- Not run by a review: the interpreter as a separate run, a
  handle of a host header, a Worker.
- Gate, on the tree of round 2:
  `gate full c7cae7e7f528c530946050007fee35a06ac2fed7 dirty:9 debug 4915/0/10 release 4892/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
  Linux and Windows: not run.

### 449.6 Not in this section

- `||=` for a defaulted `@Descriptor` member.
