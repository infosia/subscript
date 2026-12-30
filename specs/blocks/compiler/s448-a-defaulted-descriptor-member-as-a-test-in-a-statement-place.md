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

1. **The left operand of `&&` and of `||` in a statement place
   (§300 rule 2) is a test position of §441 rule 2.** At the
   pin, the left operand of `||` in that place is a position
   of a value, and the left operand of `&&` is no position.
2. **A test position takes a `boolean` member, and a nullable
   member of a type with no false value** (§447 rule 1:
   `na?: A | null = null`). The test of the second kind is the
   null test of §447. This holds for each test position of
   §441 rule 2: `if (d.na)`, `!d.na`, `d.na ? x : y`, and an
   operand of `&&` or `||` in a test. `tsc` accepts each. A
   link of an optional chain keeps its verdict (`if (q?.na)`
   is S012, for a required member too). The
   member holds a value in each object (Q33), so the test
   hides no `undefined`, and a type of §447 rule 1 hides no
   false value.
3. **If the left operand is itself `&&` or `||`, each of its
   operands is a test position**, as in each test (§441
   rule 2): `(d.on || k) && vd();`, `d.on || d.off || vd();`.
4. **No other position changes.** The right operand stays as
   it is: `k && d.on;` is rejected. `&&` as a value stays
   rejected (`const v: boolean = d.on && k;`; `tsc` gives
   TS2322). A member of another type stays rejected in a test
   (`d.n && vd();`, `if (d.s)`, a member `m?: A = new A()`).
5. **The diagnostic of a rejected member in a statement
   place** is the S100 of §441 rule 1 first, as it is for the
   same member in `if`. At the pin, `d.v || vd();` for an
   `i32` member gave only the diagnostic of the operator; the
   diagnostic of the operator can follow.
6. **No fact changes.** The test gives no fact for the member
   (§441.2): `if (d.na) { d.na.x }` stays rejected.
7. **No tier changes.** The checker gives the permit; the HIR
   of the statement is the HIR of the same statement with a
   required member.

*(Changed 2026-12-30 after the Phase Review of round 2. Rule 1
named `&&` only, and rule 2 named a `boolean` only. The review
measured that `(d.na || k) && vd();` ran at the pin and was
S100 after round 1: the test permit of the new position went
to a nullable member, and a test took a `boolean` only. The
pin accepted `d.na || vd();` and rejected `if (d.na)`. The
form is now one rule for each test position.)*

### 448.2 Acceptance

- The five S100 rows of the table run. Each output equals the
  output of the same statement with `if`.
- An accept entry, Red at the contract pin (S100), with the
  five rows, the two rows that run at the pin, the forms of
  rule 3, and a nullable member in `if`, `!`, `? :`, the
  statement `&&`, the statement `||`, and `(d.na || k) &&
  vd();`. The golden is hand-checked; a descriptor entry
  states `js-comparable: no Q33`.
- `descriptor_read_matrix`: the matrix has a nullable member
  of a reference class. The rows that change in
  `descriptor_read_controls.tsv` are the test positions and
  the statement positions of a `boolean` member and of that
  nullable member, and the statement `||` rows of each other
  type (rule 5); the round reports the list. A row with a
  required member of the same shape is the control.
- A test of rules 4, 5, and 6, with each diagnostic of a
  program compared, not only the first.
- `tsc` accepts each program that this section accepts, from
  a run of `tsc`, apart from two forms. A comparison that
  cannot hold after the test is TS2367
  (`d.on && d.on === false && vd();`; backlog item 99). A
  second test of a function member that `tsc` has as present
  is TS2774 (`if (!d.cb) { return; } if (d.cb) { … }`); a
  required member has the same verdict here (§447).
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entry.
- The rejection tables and witnesses follow, if a row names
  the form.
- `tools/gate.sh full`: exit 0.

### 448.3 The form in the code

- `nullable_has_no_false_value` (`check/expr/entry.rs`) is the
  one decision of §447 rule 1. `nullable_truth_test` and
  `decide_descriptor_read` call it.
- `decide_descriptor_read` (`check/descriptor_read.rs`) takes
  a test permit for a `boolean` member and for a member that
  the decision accepts.
- `&&` and `||` with a discarded right operand
  (`check/expr/logical.rs`) write a test permit for the left
  operand.

### 448.4 Open

1. A second test of a function member that `tsc` has as
   present is accepted; `tsc` gives TS2774. Contrived.
2. A member with a type name that does not exist
   (`m?: Aa | null = null`) in `d.m || f();` gives S016 and
   then the S100 of §441 with the type `<error>`. The pin gave
   S016 only. `if (d.m)` gives the two at the pin.
3. `d.na ? vd() : vd();` in `a634` has one output for the two
   branches. The review ran `o.na ? 1 : 2` in each literal
   case: right.
4. The `purpose` line of `a634` names a `boolean` member only.
   The entry has no literal `{ na: null }`; the review ran it:
   right.
5. The comment of
   `descriptor_statement_test_keeps_other_reads_rejected`
   names the statement test only. The name
   `pin_diagnostics_keep_their_places` has a row whose list
   is not that of the pin (rule 5), selected by its source
   text.
6. `q?.na && vd();` and `if (q?.na)` are S012; `tsc` accepts.
   At the pin too, and for a required member.

### 448.5 Phase Review

Three jobs of the coding agent and two reviews.

- Round 1: `&&` in a statement place writes a test permit for
  its left operand. The five rows of the table run. `check` of
  1,534 files and `run` of 834 files against the pin: `a634`
  is the one difference.
- Round 2: the header of `a634`. The handoff of round 1 said
  that the entry has no `js-comparable` field; each accept
  entry has one.
- Review 1 (round 1): CRITICAL 0, MAJOR 1, MINOR 6. About
  5,900 programs. MAJOR: `(d.na || k) && vd();` for
  `na?: A | null = null` ran at the pin and was S100; 15 of 35
  forms of that shape. 364 programs newly accepted, each
  accepted by `tsc`.
- Round 3: rules 1 to 6 as they are now. 39 of 2,384 matrix
  programs change against the pin: 1 by rule 1, 27 by rule 2,
  11 by rule 5. The matrix has 278 new cells for a nullable
  reference class; the 2,106 earlier cells keep each `tsc`
  verdict, and their hashes change with the shared
  declarations. `check` and `run` of 1,534 files against the
  pin, with the complete output compared: `a634` is the one
  difference.
- Review 2 (round 3): CRITICAL 0, MAJOR 0, MINOR 9. 5,940
  generated programs and about 380 written by hand, each on
  the pin, the new binary, and `tsc`. No program that ran at
  the pin is rejected, and no output changes. Each accepted
  form has the output of the same form with a required
  member. No read in a tested branch or after the statement
  is accepted. 330 newly accepted programs in the ship tier:
  each equals `run`. The emitted C for a defaulted and a
  required member differs in the file name only. `a634` is
  Red at the pin with 13 S100; the review derived the 80
  lines of the golden by hand.
- Cost of `check` over `corpus/accept`, one process for each
  file, the median of three: 2.972 s at the pin, 2.981 s
  after round 3.
- Not run by a review: the interpreter as a separate run, a
  descriptor of a host header, a Worker, a `T extends D`
  body.
- Gate, on the tree of round 3:
  `gate full 91c41e4fb2a659d3a8eb4248ded20faf269daaec dirty:13 debug 4910/0/10 release 4887/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
  Linux and Windows: not run.

### 448.6 Not in this section

- `a ||= new A()` and `xs.at(-1)` (§447.4 items 4 and 5).
