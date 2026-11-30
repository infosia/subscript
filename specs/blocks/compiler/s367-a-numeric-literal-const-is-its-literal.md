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
3. **The same operation takes its place if the place is a float.**
   `const d: f32 = 1 / 2` is accepted and gives 0.5, and `const e:
   f64 = 7 / 2` gives 3.5. `const q: i32 = 7 / 2` and `const g = 7 /
   2` give 3. So the rule exists for one kind of place.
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
   conditional branch; `K | 1`, `1 | 2`, `1 << 3`, `K * 2 + L`, and
   `-NEG` in a `u32` place; `K / 4` in an `f64` place and with no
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
- A range diagnostic for an operation on literals that wraps
  (`const x: u8 = 200 + 100`).
- A comparison, a logical operation, and `**`.
