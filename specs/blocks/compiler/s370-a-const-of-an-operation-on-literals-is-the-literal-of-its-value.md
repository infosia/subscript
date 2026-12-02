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

### 370.5 Phase Review

Form.

- One function gives the value of an operation of a numeric type
  (`constant_operation_value`,
  `compiler/src/check/constant_value.rs`). It has the steps of the
  interpreter: an operation on the bits, then the mask and the sign
  of the type. An `f32` operation runs in `f32`.
- The decision of §367 rule 1 has one function
  (`numeric_literal_initializer`,
  `compiler/src/check/mirror_constant.rs`). An initializer that is
  an operation becomes a tree of its operands. The type of the tree
  follows §367 rule 2a: the common declared type of its names, or
  the type of its first literal if it has no name.
- A literal `const` holds its value and the type of its
  declaration (`LiteralConst`).
- A module `const` has its value one time in a check
  (`literal_const_memo` of the checker). The walk over the operand
  declarations has a stack of its own and no recursion.

Measured.

| Item | Result |
|---|---|
| `a521` at the contract pin | 36 diagnostics, each S007 |
| `a522` at the pin | 8 diagnostics, each S007 |
| `r571` at the pin | S007; after, S008 "integer literal 400 out of range for `u8`" |
| `a521` after | Equal output in the three tiers and in `node`; the golden is correct by hand |
| `a522` after | Equal output in the development tier and the ship tier; the golden is correct by hand; 0.63 s for the two tiers, 1 C build |
| The value function against the interpreter (acceptance item 5) | 8,188 cases in 10 programs, 0 mismatches; 144 cases with a zero divisor give no value; 1.05 s |
| 24 integer initializers of the review: the value in an `i64` place, the binding, and the operation on typed `let` variables | Equal in the development tier and the ship tier |
| 36 mirror constant cases of the review, with `u8`, `i8`, `u16`, `u64`, `i64`, `f32`, and an alias | Equal; `SCALE * 3` for `f32 & 0.1` is 0.30000001192092896 in an `f64` place |
| The type of the tree against the type of the declaration, each review probe | Equal |
| A forward reference and a cycle | S100, as at the pin |
| A parameter, a `let`, a loop variable, and a local of the same name | Not a literal |
| The forms of rule 8 at the pin and after | Equal output. `Math.max(M, 3)` and `Math.abs(-M)` are accepted now, as for the §367 form; `tsc` accepts them |
| `tsc` 5.9.2 on `a521`, `a522`, `r571`, and each form of the section | Accepted |
| A table of 16 offsets, each from the `const` before it at two places, under `check`: the pin, the first tree, the final tree | 0.02 s, 18.95 s, 0.03 s |
| The test files | `const_of_literal_operation`: 9 tests, 0.08 s; `constant_operation_value`: 1.05 s |

Phase Review (a subagent with no context, with a build of the pin
for the comparisons): no CRITICAL, 1 MAJOR, 4 MINOR.

- MAJOR, fixed. The first tree evaluated a module `const` again at
  each reference and for each name of an initializer. The time of a
  check doubled for each level of a chain that names a `const` two
  times. The memo closes the class: the cost of a reference does not
  depend on the count of paths. A test holds a chain of 40 levels.
- MINOR, fixed: a chain of 800 module constants stopped the first
  tree with a stack overflow; the header of `a522` had no cost line;
  one test had no control.
- MINOR, open: §370.6 items 1 and 2.

`tools/gate.sh full` on the tree before this record:

```text
gate full 922c0c1d88d984ac60120d4889d60b447ff62617 dirty:20 debug 4365/0/10 release 4342/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 370.6 Open

1. *(contrived)* A module `const` whose initializer has a
   diagnostic can have a value (rule 6): `const M = K * 2; const K
   = 4;` gives S100 for the order, and `const a: u8 = M` adds no
   diagnostic. The program is rejected. A local `const` has the
   check of rule 6.
2. *(contrived)* No check compares the type of the tree of a module
   `const` with the type of its declaration. The review found no
   program where they differ.
3. *(Closed by §382, 2026-12-02.)* The check of a chain of module constants is quadratic in its
   length: 1,000 constants take 4.7 s to 11.7 s, at the pin and
   after, also with a type annotation on each. The section does not
   change it.
4. The `u64` place and the `SubAccess` argument of `a522` read the
   binding, because `SubAccess` is `u64`. The `u32`, `u8`, `f64`,
   `u16`, `i64`, and array places hold the rule.
5. The items of §370.4.
