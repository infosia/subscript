<!-- §367 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 367. A numeric literal const is its literal, and an operation on literals has the type of its place

*(Added 2026-11-30.)* Origin: `specs/tracking/backlog.md` item 42
(§364.4), and the owner decision of 2026-11-30 to proceed.

Problem, measured at `4139fa0b` with `tsc` 5.9.2 and the options of
`tsconfig.json`. With `const K = 64; const H = 0.5; const NEG = -3;`
at module level and `const L = 7;` in the function:

1. **A reference to a numeric `const` has the type `i32` or `f64`
   in each place.** `const a: u8 = K`, `const b: u32 = K`, `const c:
   f32 = K`, `const i: f32 = H`, `const j: i8 = NEG`, `take8(K)` for
   a `u8` parameter, a field `n: u16 = K`, `const xs: u8[] = [K,
   L]`, and `q = K` for `q: u8` are each S007. The same form with
   the literal is accepted. `tsc` accepts each form.
2. **An operation on two literals has the type `i32` in an integer
   place.** `const f: u32 = 1 | 2`, `const g: u32 = 1 << 3`, and
   `const u: u64 = 1 << 40` are S007. `tsc` accepts each.
3. **An arithmetic operation takes its place.** `const d: f32 = 1 /
   2` is accepted and gives 0.5, and `const e: f64 = 7 / 2` gives
   3.5. `const q: i32 = 7 / 2` and `const g = 7 / 2` give 3. `const
   z: u32 = 1 + 2` is accepted. *(Corrected 2026-11-30 by the
   implementation round: the first text stated that only a float
   place gives its type. The operators `+`, `-`, `*`, `/`, and `%`
   give each numeric place to their literal operands at the pin.
   The bitwise operators and the shifts do not.)*
4. **A literal operation wraps.** `const x: i32 = 2147483647 + 1`
   gives -2147483648, and `b + 100` for `b: u8 = 200` gives 44. The
   checker has no evaluation of a constant expression.
5. **§339 rule 1 gives a string `const` its literal** in a literal
   place, for a local `const` and a module `const`, also through an
   import. A numeric `const` has no such rule.
6. **§364 has the mechanism.** The decision of the type of a numeric
   literal takes its default type as an input, and one predicate
   states that an expression takes a literal place (§364 rule 4a).

### 367.1 Rules

1. **A numeric literal `const` is a `const` declaration with no
   type annotation whose initializer is a numeric literal, a `-`
   before a numeric literal, or the name of a numeric literal
   `const`.** The rule applies to a local `const` and to a module
   `const`, also through an import and a re-export.
2. **A reference to a numeric literal `const` takes a literal
   place** (§364 rule 4a). The checker gives it the type that the
   place gives the literal of its value. If the place gives no
   type, the reference has the type of the declaration, as today.
2a. **Where operands give each other a place, there are three
   strengths.** An expression that is not a literal form has its
   type. A name that stands for a literal (a numeric literal
   `const`, a mirror constant) has the type of its declaration. A
   literal has no type of its own. A weaker operand takes its place
   from a stronger one. Two names with different declared types
   give each other no place. A literal form that holds a name has
   the strength of a name. A place from outside gives its type to
   each literal form. The consumers are the operands of a binary
   operation and of a comparison, the branches of a conditional,
   the elements of an array literal, and the candidates of a type
   parameter. So `1 / H` for `const H = 0.5` has the type `f64`, as
   at the pin, and `1 | Flags_A` has the type of `Flags_A`.
   *(Added 2026-11-30 after the Phase Review.)*
2b. **A `-` before a name that stands for a literal is the literal
   of the negated value in a numeric place.** `const a: u32 = -K`
   for `const K = 64` is S008. *(Added 2026-11-30.)*
3. **The range rule of a literal applies.** `const a: u8 = K` with
   `const K = 300` is S008. An integer literal `const` in a float
   place has the float type, and a float literal `const` in an
   integer place has the diagnostic of the float literal there.
4. **The declaration does not change.** `const K = 64` has the type
   `i32`, and `const BIG = 5000000000` stays S008. A `const` with a
   type annotation (`const K: i32 = 64`) is not a numeric literal
   `const`: it has its type in each place.
5. **A `let` is not a literal.** `let z = K; const y: u32 = z;`
   stays S007.
6. **An operation takes a literal place if each operand takes a
   literal place.** The operations are the binary `+`, `-`, `*`,
   `/`, `%`, `|`, `&`, `^`, `<<`, `>>`, `>>>`, the unary `-` and
   `~`, and parentheses. In a place with a numeric type `T`, each
   operand has the type `T`, and the operation is the operation of
   `T`. The rule is recursive: `(1 | 2) << K` in a `u32` place has
   three `u32` operands.
7. **The value is the value that the same operation gives for
   operands of the type `T`** (problem 4). `const u: u64 = 1 << 40`
   gives 1099511627776, as `(1 as u64) << (40 as u64)` gives. The
   checker evaluates no constant expression. If an operation of
   `T` is not in the language (`%` or a shift for a float type),
   the diagnostic of that operation stays.
8. **With no type from the place, nothing changes.** `const g = 7 /
   2` gives 3, and `1 | 2` has the type `i32`.
9. **A mirror constant follows rule 6**, because it takes a literal
   place (§364 rule 4a). `const f: u64 = Flags_A | Flags_B` for a
   `u32` alias is accepted and has the type `u64`.
10. **Each consumer of a literal place has the rule**: the place of
    a declaration, an assignment and a compound assignment, an
    argument, a `return`, a field initializer, a default parameter,
    an array literal element, a conditional branch, a template
    element, and a candidate of a type parameter.
11. **A program that the checker accepted before this section has
    the same meaning.** Each form of this section is a diagnostic
    at the pin, or has no type from its place.
12. **The three tiers agree.**

### 367.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 is
   rejected with S007 at each form of problems 1 and 2.
2. **An accept entry**, `corpus/accept/a518-numeric-literal-const.ts`.
   It has a module `const`, a local `const`, a negative one, a
   float one, a `const` named by another `const`, and an imported
   one if the entry form allows a second module. It prints: each in
   a `u8`, a `u32`, an `i64`, and an `f32` place; an argument; a
   field initializer; an array element; a compound assignment; a
   conditional branch; `K | 1`, `1 | 2`, `1 << 3`, and `K * 2 + L` in a
   `u32` place; `-NEG` in an `i64` place; `K / 4` in an `f64` place and with no
   place; and `1 << 40` in a `u64` place. The golden is checked by
   hand. The entry is `js-comparable: yes` if `node` prints the
   golden; a line that `node` prints in a different way moves to a
   second entry whose header cites the collision.
3. **A reject entry**,
   `corpus/reject/r570-numeric-literal-const-range.ts`: rule 3, `const
   K = 300; const a: u8 = K;` gives S008. The header states what
   `tsc` does, measured.
4. Unit tests in the same commit, each with the literal form as its
   control in the same test: each place of rule 10; rule 4 (an
   annotated `const` keeps S007); rule 5; rule 6 for each operator
   in an integer place and in a float place; rule 7 for `%` and a
   shift in a float place; rule 8; rule 9; a local `const` that
   hides a module `const` of the same name; a `const` in a lambda
   that names a `const` of the enclosing function.
5. A test of rule 11: the types of the forms of rule 8 are equal at
   the pin and after, and each accept entry of the corpus keeps its
   golden.
6. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it (design invariant 5). Measured at the
   pin: `tsc` accepts each form of problems 1 and 2.
7. The texts that state the numeric literal rule are correct: the
   language reference, the tutorials, and each rejection block
   whose "TypeScript accepts" example this section now accepts.
   The report lists each `collisions.md` row that states the old
   rule, for the contract owner.
8. Cost: one accept entry with no loop. The compile time of the
   checker tests is not measured; `perf-gate` runs in the full gate.
9. `tools/gate.sh full` passes.

### 367.3 Sections this one amends

- §364 rule 4 and its Phase Review record: `const f: u64 = Flags_A
  | Flags_B` is accepted (rule 9).
- §364.4: the two items of backlog item 42 close.
- §56: an operation on literals reads its literals at the width of
  its place.

### 367.4 Not in this section

- A `const` whose initializer is an operation (`const M = K * 2`).
  It has its type in each place: the checker evaluates no constant
  expression. `tsc` accepts `const b: u32 = M`.
  *(Closed 2026-12-01 by §370.)*
- A range diagnostic for an operation on literals that wraps
  (`const x: u8 = 200 + 100`).
- A logical operation and `**`. A comparison is not an operation
  of rule 6; its operands follow rule 2a.

### 367.5 Phase Review

Form.

- One record states a name that stands for a numeric literal, with
  two sources: a mirror constant and a numeric literal `const`
  (`LiteralName`, `compiler/src/check/mirror_constant.rs`). A scope
  holds its local numeric literal `const`s. A module `const` is read
  from its declaration, also through an import and a re-export.
- `place_strength` returns one of three strengths for an expression
  (rule 2a). Each consumer reads it.
- A reference folds to a literal only if its place gives a numeric
  type that is not the type of the declaration. In each other place
  it stays a read of the binding, so the HIR of a program that the
  pin accepts does not change.
- The bitwise operators and the shifts give a numeric place to
  operands that are literal forms.

Measured.

| Item | Result |
|---|---|
| `a518` at the contract pin | 40 diagnostics S007 |
| `a518` | Equal output in the interpreter, the development tier, the ship tier, and `node` |
| `a519` (`js-comparable: no`, C3) | Equal output in the three tiers; `node` prints `shift 256 8`, `divide 3.5 3.5 3.5`, `wrap 257 2147483648 6400000000` |
| The goldens of `a518` and `a519`, by hand | Correct |
| `r570` under `tsc` | Accepted |
| A CLI built at the pin against the first round, `const H = 0.5` | `1 / H`, `2 * H`, `1 - H`, `0 < H`, `t ? 1 : H`, `pair(H, 3)`: accepted at the pin, rejected by the first round |
| The derived test of rule 11, 998 forms | 376 results differ on the first round; 0 after rule 2a; 1.7 s |
| The class that the derived test excludes by rule | An equality of two literal forms with different values (48 forms): S100, and `tsc` gives TS2367 |
| `const a: u32 = -K` | Accepted with 4294967232 on the first round; S008 after rule 2b |
| `1 \| Flags_A` for a `u32` alias | `i32` before rule 2a; the alias type after |
| The review probes of values in the two native tiers | Equal to the operation of the place type |

Phase Review (a subagent with no context, with a CLI built at the
pin): no CRITICAL, 2 MAJOR, 2 MINOR.

- MAJOR: rule 11 did not hold for a float literal `const` after an
  integer literal. The cause was the form: a name had the strength
  of a literal. Rule 2a changes the form.
- MAJOR: the test of rule 11 was a hand list and did not have the
  class. The derived test compares each generated form with the
  same form over annotated declarations.
- The two MINOR are §367.6 items 1 and 2.

`tools/gate.sh full` on the tree before this record:

```text
gate full 83827f8e4a9bd615f3c56aa05b57fbd6eeeef48e dirty:24 debug 4333/0/10 release 4310/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 367.6 Open

1. `a518` has no imported `const`. A unit test holds the import and
   the re-export, and the review ran both in the development tier.
2. A comparison of a typed operand with a numeric literal `const`
   (`u === K` for `u: u8`) is accepted now. It follows from rule 2a.
3. `[LIMIT, NEG]` for a `u32` constant and an `i32` constant is S007
   (rule 2a: two names). The literal form `[5, -40]` is accepted as
   `i32[]`.
4. The range message of `-K` has the value with its sign, and the
   message of the literal `-64` has `64`.
5. The items of §367.4.
