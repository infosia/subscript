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
   the exact value.** It is the integer `e` with
   `10^e ≤ |x| < 10^(e+1)`, where `x` is the exact value of the
   double. The fixed-digit texts are `toExponential(digits)` with
   `digits` given, and `toPrecision(digits)`.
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
   table, two more values of the class, and four controls. The values
   of the class: `(1e-6).toPrecision(17)` is `9.9999999999999995e-7`
   (the pin prints `0.0000010000000000000000`), and
   `(1e23).toPrecision(16)` is `9.999999999999999e+22` (the pin prints
   `1.000000000000000e+23`). The controls, which the pin prints
   correctly: `(1e21).toExponential(20)` is
   `1.00000000000000000000e+21`, `(1e-7).toExponential(2)` is
   `1.00e-7`, `(1e-7).toPrecision(2)` is `1.0e-7`, and
   `(123.456).toPrecision(21)` is `123.456000000000003070`. Its golden
   holds the Correct column. The three tiers and node agree with it.
3. Unit tests in `runtime/src/num.rs` assert each row of the table
   and each value of item 2. They also assert the subnormal
   `f64::from_bits(1)` at 1 and at 20 digits. They assert one value
   of the class at each limit of the range: `toPrecision(100)` and
   `toExponential(100)`.
4. A unit test checks the class, not the named sites. The values are
   each power of ten from `1e-323` to `1e308` as a double, and its
   two neighbours on each side. The precisions are 1, 2, 16, 17, 18,
   and 21. For each pair, the significand and the exponent equal
   those of a second derivation. The second derivation does not read
   the shortest text and does not call `rounded_significand`. The
   test states its cost.
5. Each other test and each golden is unchanged.
6. `tools/gate.sh full` passes.

### 408.3 Sections this one amends

- `stdlib.md` §11.5: the digits of `toExponential(digits)` and
  `toPrecision(digits)` follow rules 1 to 3.

### 408.4 Not in this section

- A change of `fmt_f64`, `toFixed`, or the radix text.

### 408.5 Phase Review

Form.

- `exact_decimal_exponent` (`runtime/src/num.rs`) gives the exponent
  of rule 1. It estimates the exponent from the bit length and then
  corrects it with integer comparisons of the exact scaled fraction.
  It does not read the shortest text.
- `rounded_significand` takes that exponent, so the quotient has the
  full count of digits before the rounding. The branch that padded a
  short digit string is gone.
- The fix is not the candidate of the review finding. The candidate
  kept the exponent of the shortest text and corrected it.

Measured.

| Item | Result |
|---|---|
| `a551` at the contract pin, development tier | The Result column of the table. The two more values of §408.2 item 2 are also wrong |
| The class test at the pin, with `rounded_significand` unchanged | 298 of 3,159 values and 997 of 18,954 pairs differ |
| `a551` now: development tier, ship tier, node v24.22.2 | Each equals the golden |
| The class test now | Passes; 0.7 s in debug and 0.07 s in release |
| `toPrecision(1..=100)` and `toExponential(0..=100)` of 6,575 doubles, development tier, against exact fractions | 1,979,075 results, each byte-identical |
| One `to_precision` call in release, typical values, 2 to 17 digits | 152 to 199 ns at the pin; 162 to 216 ns now |
| The same, values near `1e±300` and subnormals | 650 to 700 ns at the pin; 1,010 to 1,155 ns now |

The golden and each expected string of the unit tests come from exact
decimal arithmetic on the exact value of the double. node prints the
same text for each.

Review. One review of the cumulative diff, with no context.

- No CRITICAL finding and no MAJOR finding.
- MINOR, fixed: a comment of `exact_decimal_exponent` named two loops;
  the code has one.
- MINOR, fixed: `a551` and a unit-test comment named two values of
  the class as controls. The contract named them so too; item 2 of
  §408.2 now names them values of the class.
- MINOR, fixed: no test had a precision above 21. Item 3 of §408.2
  and the unit test gain one value at each limit of the range.
- MINOR, fixed: three sentences of this section had more than 25
  words.
- The corrections have no second review.
- No review reproduced the count of §408 item 4 (298 of 6,159). The
  class test has a different set of values, and 298 of them fail at
  the pin.

`tools/gate.sh full` on the tree before this record:

```text
gate full aafd972fed72c9bca7b4eb1d7f23919c6cd0fc82 dirty:5 debug 4612/0/10 release 4589/0/10 skips 2/0 clippy 5/10/13 goldens-moved 0 exit 0
```
