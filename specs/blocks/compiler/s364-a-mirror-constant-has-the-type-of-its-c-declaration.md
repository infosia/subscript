<!-- §364 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 364. A mirror constant has the type of its C declaration

*(Added 2026-11-30.)* Origin: `specs/tracking/backlog.md` item 22,
and the owner decision of 2026-11-30 for the mirror form of rule 1.

Problem, measured at `82431c07` with `tsc` 5.9.2 and the options of
`tsconfig.json`:

1. **`bind` drops a plain integer constant with no message.** For a
   header with `typedef uint32_t Flags; static const Flags Flags_A =
   1; static const uint32_t MAX_ITEMS = 64;` the mirror has
   `declare const Flags_A = 1;` and no `MAX_ITEMS`. A use of
   `MAX_ITEMS` is S016.
2. **A mirror constant has the type `u64` at each use** (§136). With
   the alias `type Flags = u32`, each of `const f: Flags = Flags_A`,
   `host_set(Flags_A)`, and `host_set(Flags_A | Flags_B)` is S007
   "implicit numeric conversion from `u64` to `u32`". `i < Flags_B`
   with `i: i32` is S007 "mixed-type arithmetic". `tsc` accepts each
   form. Only an alias of `uint64_t` works.
3. **A literal alone does not give the flag form.** `const f: u32 =
   1 | 2` and `const s: u32 = 1 << 3` are S007: an operation on two
   literals has the type `i32`. So a constant that is only its
   literal does not give `host_set(Flags_A | Flags_B)`.
4. **A constant of a signed alias fails `bind`** (§136 rule 1a). The
   reason was the `u64` type of problem 2.
5. **An ambient declaration cannot have a type and a value.** `tsc`
   rejects `declare const X: u32 = 64;`. `tsc` accepts `declare
   const X: u32 & 64;` and gives `X` the literal type `64`. With
   that form `tsc` accepts each use of problem 2, and also `let acc
   = Flags_A; acc |= Flags_B;`, `const n: u8 = LIMIT`, and `for
   (let k: i32 = 0; k < LIMIT; k++)`.

### 364.1 Rules

1. **The mirror form of a constant is `declare const X: T & V;`.**
   `T` is a sized integer type (`i8`, `u8`, `i16`, `u16`, `i32`,
   `u32`, `i64`, `u64`) or an alias of the mirror whose scalar is one
   of those. `V` is an integer literal, with a `-` before it for a
   negative value.
2. **The constant has the type `T` and the value `V`.** The checker
   reads the digits of `V` exactly. A value above 2^53 is exact in
   the checker; `tsc` reads it as a `number`.
3. **`V` must be a value of the scalar of `T`.** A value out of the
   range is S100 at the declared name, with a message that names
   the value and the type.
4. **A reference follows the integer literal of its value.** The
   checker gives a reference the type that the place gives an
   integer literal `V` (§56). If the place gives a literal no type,
   the reference has the type `T`, where a literal has `i32`. So
   `Flags_A | Flags_B` has the type `Flags`, `i < MAX_ITEMS` has an
   `i32` operand, and `let acc = Flags_A` gives `acc` the type
   `Flags`.
4a. **One predicate states that an expression takes a literal
   place.** It is true for an integer literal and for a direct
   reference to a constant. Each decision of the checker that reads
   the syntax of an integer literal reads that predicate: the place
   of an operand, a hint place (a conditional branch, an array
   literal element), and the candidates of a type parameter. So
   `t ? 1 : Flags_A`, `[x, LIMIT]` with `x: u8`, and `pair(x, LIMIT)`
   for `pair<T>(a: T, b: T)` have the result of the same form with
   the literal.
5. **The range rule of a literal applies.** `const n: u8 = LIMIT`
   with the value 300 is the range diagnostic of a literal in that
   place. The message has the value of the constant with its sign.
6. **A reference lowers to an integer constant.** No tier has a
   global for a mirror constant. The three tiers give the same
   value.
7. **A comparison of a constant with a different constant value
   is rejected.** One operand is a direct reference to a constant.
   The other operand is a direct reference to a constant with a
   different value, or an integer literal with a different value.
   The operators are `===`, `!==`, `==`, and `!=`. The diagnostic
   has a `TscRejects` class: `tsc` gives TS2367 for each form
   (measured).
8. **The form of §136 rule 1 goes.** `declare const X = 1;` in a
   mirror is the S100 of §136 rule 2, and its message names the form
   of rule 1. Each other mirror variable declaration keeps that S100.
   Program source does not change.
9. **`bind` emits each member of a scalar alias in the form of rule
   1**, with the alias as `T`. `V` is the value of the constant in
   the scalar of the alias: an unsigned value for an unsigned
   scalar, and a signed value for a signed scalar. `bind` no longer
   fails for a signed alias (§136 rule 1a).
10. **`bind` emits each file-scope integer constant of a plain
    type** (`static const uint32_t MAX_ITEMS = 64;`, and the form
    with no `static`) in the form of rule 1. `T` is the sized integer
    type that `bind` gives the C type in a function signature. The
    constants are in source order. A variable with no `const`
    qualifier is not a constant, and `bind` does not emit it.
11. **`bind` does not emit a constant whose C type has no sized
    integer type** (a `float`, a `double`, a `bool`, a pointer, a
    struct). That does not change.
12. **Each committed mirror is the output of `bind`.**
    `corpus/interop/interop.generated.d.ts` and
    `examples/engine/engine.generated.d.ts` have the form of rule 1.

*(Amended 2026-11-30 by §365 rule 3a.)* A plain constant of a
`long` type has the sized type of its width and its sign on the
target. Rule 11 does not name `long` any more.

### 364.2 Acceptance

1. **Red first.** At the contract pin, a mirror with `declare const
   A: u32 & 1;` and a read of `A` is rejected. The round records
   the diagnostic. At the pin, `bind` of the header of problem 1 has
   no `MAX_ITEMS`.
2. **`corpus/interop/interop.h` gains constants**: an alias of
   `uint32_t` with three members, an alias of `int32_t` with one
   negative member, a plain `uint32_t` constant, a plain `int32_t`
   constant with a negative value, a plain `uint8_t` constant, and a
   plain `uint64_t` constant with all bits set. The header gains no
   function. The mirror is regenerated.
3. **An accept entry**, `corpus/accept/a515-interop-typed-constants.ts`.
   It prints: the `|` of two members of the `u32` alias, in a place
   of the alias type and as an argument of a script function with
   that parameter type; an accumulation (`let acc = A; acc |= B;`);
   a test `(f & A) !== 0`; a loop with the plain `u32` constant as
   its bound and an `i32` counter; the negative constants; the
   `u64` constant; the plain `u32` constant in a `u8` place and in an
   `i64` place; one constant in a template. The golden is checked by
   hand.
4. `a33` and `a36` keep their goldens. If a source of the corpus or
   of `examples/` needs a change, the report lists the file and the
   reason.
5. Unit tests in the same commit: rule 3 (a value out of range, for
   an unsigned and for a signed type); rule 5; rule 7 with a control
   (two constants with the same value are accepted); rule 8 (the old
   form, with the new message); a `T` that is not a sized integer
   (`f32 & 1`, `string & 1`) and a `V` that is not an integer
   literal are S100 at the declared name; a duplicate name keeps
   S017.
6. `bindgen` tests: rule 9 for an unsigned and a signed alias; rule
   10 for each sized integer type, with a negative value and with
   `~(uint64_t)0`; rule 11 (a `float` constant is not in the
   output); the byte-identical regeneration test passes.
7. `tsc` accepts each committed mirror and `a515` (the `tsc` gate).
8. The texts that state the mirror constant form are correct: the
   header comment that `bind` writes, the generated API text and
   language reference, the tutorials in `docs/`, and each rejection
   block that shows the form.
9. Cost: one accept entry with no loop above 64 turns. The header
   states the measured time of its tiers.
10. `tools/gate.sh full` passes.

### 364.3 Sections this one amends

- §136 rule 1: the accepted form is rule 1 of this section.
- §136 rule 1a: rules 9 and 10 of this section replace it.
- §13: a flag constant has the type of its alias, not `u64`.

### 364.4 Not in this section

- An integer `#define` (`#define LIMIT 16`). `bind` does not emit
  it. It is the next section of backlog item 22.
- A `float` or a `double` constant.
- A module `const K = 64` in program source. It has the type `i32`
  at each use, and `tsc` accepts `const b: u32 = K`.
- An operation on two literals in a place of a different type
  (`const f: u32 = 1 | 2`, problem 3).
- A constant that a `const` copies and that a comparison then reads
  (`const c = Flags_A; c === Flags_B`). `tsc` gives TS2367; rule 7
  covers the direct forms only.
- `subscript run` has no `--mirror` option, so the CLI does not run
  a program with a mirror in the development tier. The test
  harness runs it.

### 364.5 Phase Review

Form.

- `compiler/src/check/mirror_constant.rs` holds the record of a
  constant (its value and its type), the check of the form, the
  predicate of rule 4a (`takes_literal_place`), and the check of
  rule 7.
- The decision of the type of an integer literal takes its default
  type as an input (`number_at_place`,
  `compiler/src/check/expr/literal.rs`): `i32` for a literal, `T`
  for a constant. The checker has one copy of the literal rules.
- A reference lowers to an integer literal expression of HIR. No
  crate after the checker changes.
- `bind` gives a constant its value in the scalar of its type
  (`Constant::mirror_value`) and uses the type mapping of a function
  signature.

Measured.

| Item | Result |
|---|---|
| A mirror with `declare const A: u32 & 1;` at the contract pin | S100, the message of the old form |
| `Flags_A \| Flags_B`, `let acc = Flags_A` with `type Flags = u32` | The type `u32` |
| `const f: u64 = Flags_A \| Flags_B` | S007, as the literal form |
| The emitted C of a program with constants | No global; each value is an immediate |
| `a515` | Equal output in the interpreter, the development tier, and the ship tier; 0.059 s and 0.776 s for the two native tiers in the sweep |
| The golden of `a515`, by hand from `interop.h` | 3, 19, 17, `true false`, 10, `-3 -40`, 18446744073709551615, `5 5`, `byte=200` |
| `a33`, `a36` | Goldens equal; comments only changed |
| `tsc -p tsconfig.json` with the two mirrors and `a515` | Exit 0 |
| `tsc` on `Flags_A === 2`, `2 !== Flags_A`, `Flags_A == Flags_B` | TS2367 for each |
| `bind` on `float`, `double`, `bool`, `char*`, `char`, `long` constants | Exit 0; none is in the output |
| Ship-tier values of the review probes (`as` conversions, the `i64` minimum, the `u64` all-bits value) | Equal to the C values |

The rounds found these errors of the first contract text. The range
message has the value with its sign (rule 5). Rule 7 named two
operators and the constant form only; `tsc` gives TS2367 for the
four operators and for a literal operand.

Phase Review (a subagent with no context): no CRITICAL, 1 MAJOR, 7
MINOR.

- The MAJOR: a constant in a hint place did not follow its literal
  (`t ? 1 : FC`, `[x, LIMIT]` with `x: u8`, `pair(x, LIMIT)`). The
  cause was a class: decisions that read the syntax of a literal.
  Rule 4a changes the form to one predicate. The fix round listed
  each such site of the checker and moved four: the hint place, the
  candidates of a type parameter, the integer identity of a `const`
  initializer, and the default of a parameter property. Each test
  row has the literal form as its control.
- Two MINOR are fixed: `bind` emitted a variable with no `const`
  qualifier, and three files had a comment with the old form.
- Five MINOR are in §364.6.

`tools/gate.sh full` on the tree before this record:

```text
gate full d9632da3702ef9cf469f4e81b2a86c63055ca0b0 dirty:46 debug 4296/0/10 release 4273/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 364.6 Open

1. Closed by §367 rule 2b. *(contrived)* `const x: u32 = -LIMIT;` is accepted and has the
   wrapped value 4294967291. The literal form `-5` is S008.
2. *(contrived)* An operation on constants of a narrow type in a
   place with no type has the width of `T`: `BYTE + BYTE` with
   `BYTE: u8 & 200` gives 144. The C expression gives 400.
3. *(contrived)* For two values above 2^53 that `tsc` reads as one
   `number`, rule 7 rejects a comparison that `tsc` accepts.
   `switch (FA) { case FB: }` is accepted, and `tsc` gives TS2678.
4. *(contrived)* `declare const A: 1 & u32;` and `declare const A:
   number & 1;` give one diagnostic at the type, not at the name.
5. *(contrived)* `bind` does not compare a constant name with the
   names of the prelude. `static const int32_t print = 4;` gives a
   mirror that `tsc` rejects (TS2451) and that `check` accepts.
6. `enum E { A = LIMIT }` is rejected ("enum members must have
   integer literal values"). `tsc` accepts it.
7. *(§367 rule 2a states this result.)* `pair(LIMIT, NEG)` for `pair<T>(a: T, b: T)` is S100 with the
   candidates `u32` and `i32`. `pair(5, -40)` is accepted. Each
   constant takes its `T` where the place gives no type (rule 4).
8. *(contrived)* A `readonly` field with a constant initializer does
   not have the literal type of §316: a store of a different value
   is accepted (`tsc`: TS2322), and `this.n = LIMIT` for
   `readonly n = 5` is rejected (`tsc` accepts).
9. A constant whose type is a scalar alias of an included header is
   not in the mirror, and `bind` gives no message. The behaviour is
   older than this section. *(Closed 2026-12-01 by §369.)*
10. The items of §364.4. §365 closed the integer `#define`.
