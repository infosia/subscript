<!-- §448 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 448. A defaulted descriptor member as a test in a statement place

*(Added 2026-12-30.)* Origin: backlog item 110; §447.4 item 1.
Owner decision of 2026-12-30: §441 rule 2 takes the place.

Problem, measured at `ac576f02`. `D` has the member
`on?: boolean = true`, `vd` is a `void` function, `k` is a
`boolean`, and `a` is an `A | null`.

| Statement | Here | `tsc` |
|---|---|---|
| `if (d.on) { vd(); }` | runs | accepts |
| `d.on \|\| vd();` | runs | accepts |
| `!d.on && vd();` | runs | accepts |
| `d.on && vd();` | S100 | accepts |
| `d.on && k && vd();` | S100 | accepts |
| `k && d.on && vd();` | S100 | accepts |
| `a && d.on && vd();` | S100 | accepts |
| `for (…; …; d.on && vd()) {}` | S100 | accepts |

The left operand of `&&` in a statement place is a truth test
(§300 rule 2, §447 rule 3). §441 rule 2 names the test of
`if` and the left operand of `||`, and does not name this
place. The member holds a value in each object (Q33), so the
test hides no `undefined`.

### 448.1 Rules

1. **§441 rule 2 takes one more position:** the left operand
   of `&&` in a statement place (§300 rule 2), for a `boolean`
   member. The left operand of `||` in that place stays a
   position, as it is.
2. **The left operand is a test.** If the left operand is
   itself `&&` or `||`, each of its operands is a position, as
   in each test (§441 rule 2).
3. **No other position changes.** The right operand stays as
   it is: `k && d.on;` is rejected. A member that is not a
   `boolean` stays rejected (`d.n && vd();`). `&&` as a value
   stays rejected (`const v: boolean = d.on && k;`; `tsc`
   gives TS2322).
4. **No fact changes.** The statement gives no fact for the
   member (§441.2).
5. **No tier changes.** The checker gives the permit; the HIR
   of the statement is the HIR of the same statement with a
   required member.

### 448.2 Acceptance

- The five S100 rows of the table run. Each output equals the
  output of the same statement with `if`.
- An accept entry, Red at the contract pin (S100), with the
  five rows and with the two rows that run at the pin. A
  descriptor entry is not `js-comparable` (C7); the golden is
  hand-checked.
- `descriptor_read_matrix`: the rows of the statement place
  for a `boolean` member change to accepted, and no other row
  of `descriptor_read_controls.tsv` changes. A row with a
  required member of the same shape is the control. The rows
  of rule 3 stay rejected with the text of the pin.
- `tsc` accepts each program that this section accepts, from
  a run of `tsc`.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entry.
- The rejection tables and witnesses follow, if a row names
  the form.
- `tools/gate.sh full`: exit 0.

### 448.3 Not in this section

- `a ||= new A()` and `xs.at(-1)` (§447.4 items 4 and 5).
