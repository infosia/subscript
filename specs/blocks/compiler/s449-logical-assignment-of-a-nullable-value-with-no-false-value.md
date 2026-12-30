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
   `p !== null ? (p = v) : p`.** `v` checks as the plain
   assignment `p = v` checks. The expression has the type of
   `p`. The statement gives no fact for `p`. The receiver and
   the index of `p` evaluate once, and `v` evaluates only when
   the assignment runs (§199 rules 1 and 2).
3. **A type parameter follows §447 rule 1:** the check of the
   definition takes `T | null`, and each instance decides by
   its type argument.
4. **Each other place keeps its verdict and its diagnostic.**
   A `string | null`, a numeric optional parameter, an alias,
   and a place with no absence are rejected for `||=` and
   `&&=` with the text of §199 rule 6. A `boolean` place stays
   as it is. A defaulted `@Descriptor` member stays rejected
   (§441 rule 1).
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
  compared: `string | null`, `n?: i32`, an alias, `a: A`, a
  defaulted descriptor member, and `f<string>` for
  `t: T | null`. `r444` keeps its diagnostic.
- A test that `p &&= v` gives no fact: a read of `p.x` after it
  is rejected, with the control `p ||= v`.
- `tsc` accepts each program that this section accepts, from a
  run of `tsc`.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entry.
- The rejection tables, witnesses, and the divergence table
  follow, if a row names the form. §199 rule 3 and rule 6 cite
  this section.
- `tools/gate.sh full`: exit 0.

### 449.3 Not in this section

- `xs.at(-1)` (§447.4 item 5).
- `||=` for a defaulted `@Descriptor` member.
