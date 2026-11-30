<!-- §368 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 368. A mirror constant can be a float

*(Added 2026-12-01.)* Origin: `specs/tracking/backlog.md` item 22
(§365.3), and the owner decision of 2026-11-30 to proceed.

Problem, measured at `7d00e05c` with `tsc` 5.9.2 and the options of
`tsconfig.json`:

1. **`bind` does not emit a `float` or a `double` constant.** For
   `static const float SCALE = 0.5f;` and `#define PI
   3.14159265358979323846` the mirror has neither name, and `bind`
   gives no message (§364 rule 11, §365 rule 4).
2. **The form of §364 rule 1 has an integer value only.** `declare
   const SCALE: f32 & 0.5;` in a mirror is S100.
3. **`tsc` accepts the form with a float.** `declare const SCALE:
   f32 & 0.5;`, `f32 & 0.1`, `f64 & 3.141592653589793`, `f64 &
   -2.5`, `f32 & 1`, `f64 & 0.0000001`, `f64 & 1e-7`, and an alias
   `Real & 0.25` for `type Real = f32` have no diagnostic. Each use
   in an `f32` place, in an `f64` place, as an argument, in `SCALE *
   2`, and in `let acc = ONE; acc += SCALE;` has no diagnostic.
   `SCALE === TENTH` for two values is TS2367.
4. A header states a scale, a tolerance, and a mathematical
   constant as a `float` or a `double` constant or macro.

### 368.1 Rules

1. **`T` of the mirror form can be `f32` or `f64`**, or an alias of
   the mirror whose scalar is one of them. `V` is then a numeric
   literal, with a `-` before it for a negative value: an integer
   literal or a literal with a fraction or an exponent.
2. **The value of the constant is `V` read as a literal of the
   scalar of `T`** (the nearest value of the type). If that value
   is not finite, the declaration is S100 at the declared name.
3. **A `T` of an integer type keeps §364 rule 1**: a `V` with a
   fraction or an exponent is S100.
4. **A reference follows the literal of its value** (§364 rules 4
   and 4a, §367 rules 2a, 2b, and 6). It is a name of §367 rule
   2a with the declared type `T`, so `1 / SCALE` has the type `T`. In a place that gives a float literal a
   type, it has that type. If the place gives no type, it has the
   type `T`, where a float literal has `f64`. In an integer place it
   has the diagnostic of the float literal there.
5. **A reference lowers to a float constant of its type.** The
   three tiers give the same value.
6. **§364 rule 7 applies**: a comparison of a float constant with a
   constant or a literal of a different value is rejected.
7. **`bind` emits a file-scope constant of the C type `float` or
   `double`** in the form of rule 1, with `f32` or `f64`, or with
   the alias if the C type is a scalar alias of the mirror. It is
   in the block of the plain constants, in source order.
8. **`bind` emits an object-like macro whose replacement is a
   floating constant expression** (§365 rules 1 to 6). The C front
   end gives the type and the value.
9. **`V` is the shortest decimal text that reads back to the same
   value of the type.** `0.1f` is `0.1`, and `1.0` is `1`. The text
   has no exponent.
10. **A value that is not finite is not emitted** (`INFINITY`,
    `NAN`), and a constant of `long double` is not emitted. `bind`
    gives no message, as for each other constant outside the form.
11. **Each committed mirror is the output of `bind`.**

### 368.2 Acceptance

1. **Red first.** At the contract pin a mirror with `declare const
   SCALE: f32 & 0.5;` is rejected, and `bind` of the header of
   problem 1 has neither name.
2. Unit tests of the checker, each with the float literal form as
   its control in the same test: rule 4 in an `f32` place, an `f64`
   place, an argument, an array element, `SCALE * 2` with no place,
   `let acc = ONE`, and an integer place; rule 2 (`f32 & 1e40` is
   S100 at the name; `f32 & 0.1` is accepted); rule 3; rule 6 with
   a control of two constants with the same value; an alias `T`.
3. A test of rule 5: a program with float constants prints the
   same values in the interpreter and the development tier, and the
   module has no global for them. The values include `0.1` as an
   `f32` (printed as the language prints that `f32`) and a
   negative `f64`.
4. `bindgen` tests, each with a control: rule 7 for `float`,
   `double`, and an alias of `float`; rule 8 for a float literal
   with a suffix, an expression of two macros, and a `double`
   expression; rule 9 for `0.1f`, `1.0`, `1e-7`, `1e21`, and
   `-2.5`, with a read of each text back to the bits of the C
   value; rule 10.
5. **`corpus/interop/interop.h` gains** a `float` constant, a
   `double` constant, and a float macro. The mirror is regenerated.
6. **An accept entry**, `corpus/accept/a519-interop-float-constants.ts`:
   each constant in an `f32` place and an `f64` place, one in an
   operation, and one as an argument of a script function. The
   golden is checked by hand.
7. `tsc -p tsconfig.json` accepts the mirrors and the entry.
8. The byte-identical regeneration tests pass, and each other
   accept entry keeps its golden.
9. Cost: one accept entry with no loop. The report states the wall
   time of `bind` on `corpus/interop/interop.h` at the pin and
   after.
10. `tools/gate.sh full` passes.

### 368.3 Sections this one amends

- §364 rules 1, 3, and 11, and §365 rule 4: a float constant is in
  the form.
- §365.3: the float item closes.

### 368.4 Not in this section

- `f16`, and a C type of `long double`.
- A string macro.
- A value that is not finite.
