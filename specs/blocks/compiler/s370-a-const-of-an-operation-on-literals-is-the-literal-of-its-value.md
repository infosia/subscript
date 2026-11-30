<!-- §370 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 370. A `const` of an operation on literals is the literal of its value

*(Added 2026-12-01.)* Origin: `specs/tracking/backlog.md` item 42
(§367.4).

Problem, measured at `41b86418` with `tsc` 5.9.2 and the options of
`tsconfig.json`. The mirror has `type Flags = u32;`,
`declare const FA: Flags & 1;`, `declare const FB: Flags & 2;`, and
`declare const SCALE: f32 & 0.1;`.

1. **A `const` whose initializer is an operation has its type in
   each place.** With `const K = 4; const M = K * 2;`, each of
   `const a: u32 = M`, `const b: u8 = 1 << K` through a `const S`,
   `const e: f64 = M`, and `[M]` in a `u32[]` place is S007. `tsc`
   accepts each.
2. **A `const` of mirror constants has the same result.** With
   `const ALL = FA | FB;`, `const a: u64 = ALL` is S007. With
   `const TWICE = SCALE * 2;`, `const b: f64 = TWICE` is S007. A set
   of flags with a name is a usual form of a script that binds a C
   header.
3. **The operation itself is accepted in the place** (§367 rule 6):
   `const a: u32 = K * 2` and `const a: u64 = FA | FB`.
4. **The declaration has a value in its type.** Measured in the
   interpreter: `const F = 1 << 40` is 256, `const O = 2147483647 +
   1` is -2147483648, `const Q = MIN / -1` for `const MIN =
   -2147483648` is -2147483648, `const R = -7 % 3` is -1, `const D
   = -7 / 2` is -3, `const P = 0.5 * 4` is 2 with the type `f64`.
   `const Z = 7 / 0` is a trap when the module starts.
5. **The same operation in a place has a different value.** `const
   u: u64 = 1 << 40` is 1099511627776 (§367 rule 7). A name must
   have one value, so a reference to `F` cannot be the operation
   in the type of the place.

### 370.1 Rules

1. **The initializer of a numeric literal `const` (§367 rule 1) can
   be an operation of §367 rule 6** whose each operand takes a
   literal place: a numeric literal, the name of a numeric literal
   `const`, the name of a mirror constant, or such an operation.
   The rule applies to a local `const` and to a module `const`,
   also through an import and a re-export.
2. **The declaration does not change.** It has the type and the
   value that it has today (problem 4).
3. **The value of the `const` is the value of its initializer in
   the type of the declaration.** The checker evaluates it. One
   function of the checker gives the value of an operation of a
   numeric type on two values, and of a unary operation on one. It
   gives the value that the three tiers give: an integer operation
   wraps to its type, a division goes to zero, and a shift count
   has the mask of the type.
4. **A reference is a name that stands for the literal of that
   value** (§367 rules 2, 2a, 2b, and 3). Its declared type is the
   type of the declaration. So `const a: u64 = ALL` is accepted
   with the value 3, and `const a: u8 = M` for `const M = K * 100`
   with `const K = 4` is S008.
5. **A value of a float type is a float literal.** `const P = 0.5 *
   4` has the type `f64`, so `const a: u32 = P` has the diagnostic
   of a float literal in an integer place, as `const K = 2.0` has.
6. **A `const` with no value keeps its type in each place.** The
   cases are: an integer division or a remainder by zero; a float
   value that is not finite; an initializer with a diagnostic. The
   section adds no diagnostic for them.
7. **Each other initializer is not in the rule**: a call, a member
   read, an `as` conversion, a comparison, a logical operation,
   `**`, a name of a `let`, and a name of a `const` with a type
   annotation. A `const` with a type annotation is not a numeric
   literal `const` (§367 rule 4).
8. **A program that the checker accepted before this section has
   the same output.** A reference with no place has the type of
   the declaration and the value of rule 3, which is the value of
   the declaration.
9. **The three tiers agree.**

### 370.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2 is
   rejected with S007 at each form of problems 1 and 2.
2. **An accept entry**,
   `corpus/accept/a521-const-of-a-literal-operation.ts`. It has a
   module `const` and a local `const` of `+`, `*`, `<<`, `|`, and a
   unary `-`; a `const` that names another operation `const`; and a
   float one. It prints each in a `u8`, a `u32`, an `i64`, and an
   `f32` place where the value is in range, as an argument, as an
   array element, and in an operation with a typed operand. The
   golden is checked by hand. No value of the entry wraps, and no
   division has a remainder, so the entry is `js-comparable: yes`.
3. **An accept entry for the mirror constants**: `a516` or a new
   entry reads `const ALL = A | B` for two flag constants of
   `corpus/interop/interop.h` in a `u64` place, and a `const` of a
   float constant times a literal in an `f64` place. The header of
   a new entry has the form of `a520`.
4. **A reject entry**,
   `corpus/reject/r571-const-of-a-literal-operation-range.ts`:
   `const K = 4; const M = K * 100; const a: u8 = M;` gives S008.
   The header states what `tsc` does, measured.
5. **A test of rule 3 that derives its cases.** For each operator
   of §367 rule 6, each numeric type that the operator has, and a
   set of operands that holds the limits of the type, zero, one,
   -1, and a shift count at and above the width: the value of the
   function of rule 3 is equal to the value that the interpreter
   prints for the same operation on two parameters of the type. The
   test states its count of cases and its wall time. The operands
   that give a trap are in the set, and the function gives no value
   for them.
6. Unit tests, each with the operation in the place as its control
   where a control exists: rule 1 for each operand kind and a
   nested operation; rule 4 in each place of §367 rule 10 (one
   test can hold them); the values of problem 4 as references in an
   `i64` place; rule 5; each case of rule 6, with S007 in a `u32`
   place; each initializer of rule 7; an import and a re-export; a
   local `const` that hides a module `const`.
7. A test of rule 8: each accept entry of the corpus keeps its
   golden, and the derived comparison of §367 acceptance item 5
   has no mismatch.
8. The tests that compare the checker with `tsc` record the forms.
   If a form of this section is accepted and `tsc` rejects it, the
   round stops and reports it (design invariant 5).
9. The texts that state the numeric literal rule are correct: the
   language reference, the tutorials, and each rejection block
   whose "TypeScript accepts" example this section now accepts. The
   report lists each `collisions.md` row that states the old rule,
   for the contract owner.
10. Cost: two accept entries with no loop. The test of item 5 runs
    in the interpreter, in one process, with one program for each
    type or less. The report states its wall time.
11. `tools/gate.sh full` passes.

### 370.3 Sections this one amends

- §367 rule 1: the initializer forms. §367 rule 7 stays for an
  operation in a place: the checker evaluates no operation there.
- §367.4, the first item, closes.

### 370.4 Not in this section

- A range diagnostic for a declaration that wraps (`const O =
  2147483647 + 1`).
- A `const` with an `as` conversion or a type annotation as a
  literal.
- A diagnostic at compile time for a division by zero.
- A change of the lowering of the declaration.
