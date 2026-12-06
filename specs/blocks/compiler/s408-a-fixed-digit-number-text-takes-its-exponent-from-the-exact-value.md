<!-- §408 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 408. A fixed-digit number text takes its exponent from the exact value

*(Added 2026-12-06.)* Origin: a review finding against
`runtime/src/num.rs` at `b7d6e788`.

Problem, measured at `b7d6e788` with the debug CLI (`run`, the
development tier). The correct column is exact decimal arithmetic on
the exact value of the double, ties to the larger digit string. node
v24.22.2 prints the same text for each row.

| Call | Result | Correct |
|---|---|---|
| `(1e-7).toExponential(20)` | `9.99999999999999954750e-7` | `9.99999999999999954748e-8` |
| `(1e-7).toExponential(16)` | `1.0000000000000000e-7` | `9.9999999999999995e-8` |
| `(1e23).toExponential(15)` | `1.000000000000000e+23` | `9.999999999999999e+22` |
| `(1e23).toExponential(17)` | `9.99999999999999920e+23` | `9.99999999999999916e+22` |
| `(1e-320).toExponential(4)` | `1.0000e-320` | `9.9999e-321` |
| `(1e-7).toPrecision(21)` | `9.99999999999999954750e-7` | `9.99999999999999954748e-8` |
| `(1e-6).toPrecision(21)` | `0.00000999999999999999954750` | `9.99999999999999954748e-7` |
| `(1e-7).toPrecision(17)` | `1.0000000000000000e-7` | `9.9999999999999995e-8` |

1. **Rows 1, 4, 6, and 7 name a different number.** The text is a
   factor of ten from the value.
2. **The cause is the source of the exponent.** `rounded_significand`
   reads the decimal exponent from the shortest round-trip text. The
   exact value of the double `1e-7` is 9.99999999999999954748…e-8, and
   its shortest text is `1e-7`. The exponent is then one too high.
3. **With the exponent one too high, the scaled value has one digit
   fewer than the precision.** The rounding is one digit early. If it
   carries, the digits are wrong (row 2). If it does not carry, a
   branch appends a `0` and the exponent stays wrong (row 1).
4. **The class is each double below a power of ten whose shortest
   text is that power.** A report measured 298 such values in 6,159
   doubles, and no other wrong value *(the report; not run in this
   repository)*.
5. **No tier and no test sees it.** One implementation serves the
   three tiers (`stdlib.md` §11.5), so the differential gate agrees
   (core principle 12). No unit test asks for more than 2 digits of a
   value next to a power of ten. No golden holds one of the wrong
   strings (searched at `b7d6e788`).

### 408.1 Rules

1. **The decimal exponent of a fixed-digit text is the exponent of
   the exact value**: the integer `e` with `10^e ≤ |x| < 10^(e+1)`,
   for the exact value `x` of the double. The fixed-digit texts are
   `toExponential(digits)` with `digits` given, and
   `toPrecision(digits)`.
2. **The digits are the exact value at that exponent, rounded to the
   precision.** A tie rounds to the larger digit string. If the
   rounding carries to one more digit, the exponent goes up by one.
3. **The exponent of rule 2 selects the form of `toPrecision`.** The
   fixed form and the exponent form switch on it (`e < -6` or
   `e ≥ digits`).
4. **No path pads a digit string that is too short.** A digit string
   shorter than the precision is the wrong exponent, not a value to
   fill.
5. **`toExponential()` with no `digits` is unchanged.** Its digits and
   its exponent both come from the shortest text, so they agree.
6. **`toFixed` and `toString(radix)` are unchanged.**

### 408.2 Acceptance

1. **Red first.** At the contract pin, the accept entry of item 2
   prints the Result column of the table.
2. One accept entry, `js-comparable: yes`, prints each row of the
   table and these controls: `(1e21).toExponential(20)` is
   `1.00000000000000000000e+21`, `(1e-7).toExponential(2)` is
   `1.00e-7`, `(1e-7).toPrecision(2)` is `1.0e-7`,
   `(1e-6).toPrecision(17)` is `9.9999999999999995e-7`,
   `(1e23).toPrecision(16)` is `9.999999999999999e+22`, and
   `(123.456).toPrecision(21)` is `123.456000000000003070`. Its golden
   holds the Correct column. The three tiers and node agree with it.
3. Unit tests in `runtime/src/num.rs` assert each row of the table
   and each control of item 2, and the subnormal `f64::from_bits(1)`
   at 1 and at 20 digits.
4. A unit test checks the class, not the named sites: for each power
   of ten that a double holds from `1e-323` to `1e308`, and its two
   neighbours on each side, the significand and the exponent at
   precisions 1, 2, 16, 17, 18, and 21 equal those of a second
   derivation. The second derivation does not read the shortest text
   and does not call `rounded_significand`. The test states its cost.
5. Each other test and each golden is unchanged.
6. `tools/gate.sh full` passes.

### 408.3 Sections this one amends

- `stdlib.md` §11.5: the digits of `toExponential(digits)` and
  `toPrecision(digits)` follow rules 1 to 3.

### 408.4 Not in this section

- A change of `fmt_f64`, `toFixed`, or the radix text.
