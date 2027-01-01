<!-- §454 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 454. A truth test of a `never` value

*(Added 2027-01-01.)* Origin: backlog item 113; §453.3 item 2;
`specs/tracking/m113-uses-of-a-never-value.md`.

Problem, measured at `05c957ed` with the release CLI, `tsc`,
and `node`. The prelude is `class A { x: i32 = 1; }`,
`function use(a: A): i32 { return a.x; }`, and
`let o: A | null = null;
xs.forEach((v: A): void => { o = v; });`.

| Statements | Here | `tsc` |
|---|---|---|
| `if (o) { print(`${use(o)}`); }` | accepts | accepts |
| `if (!o) { return; } if (o) { print(`${use(o)}`); }` | S011 | accepts |
| `if (!o) { return; } o && vd();` | S011 | accepts |
| `if (o) { if (o) { print(`${use(o)}`); } }` | S011 | accepts |
| `if (o !== null) { print(o ? "t" : "f"); }` | S011 | accepts |
| `if (o !== null) { while (o && i < 1) { i++; } }` | S011 | accepts |
| `if (o !== null) { if (o !== null) { print(`${use(o)}`); } }` | accepts | accepts |
| `if (o !== null) { if (o) { print(`${o.x}`); } }` | S011 at the test | TS2339 at the member |

The first truth test of the place is accepted (§447). After it,
`tsc` types the place as `never` (§378 rule 8), and a second
truth test is S011: the truth test is not a use of §395 rule 1.
The written null test of the same value is such a use, and it
is accepted. §447 rule 2 states that the truth test is the
written test. The prototype of M113 gave the permit to a
position, and a member receiver shares the position of its
expression. §452 rule 6a keys a `never` value by its extent,
so the permit can name the tested operand.

### 454.1 Rules

1. **A truth test of a `never` value is the written null test
   of that value.** The truth tests are those of §447 rule 3.
   The value is a `never` value of §402 rule 1. Its type with
   the absence is in the list of §447 rule 1. The written test
   has the spelling of the absence of the place (§453 rule 2a):
   `o !== null`, or `u !== undefined`.
2. **The verdict and the facts are those of the written
   test.** The read of the tested operand starts no S011. The
   place keeps the facts of §378 rule 8 in each branch and
   after the statement: a member read, a call, and an element
   read in the branch stay S011. §395 rule 1a holds.
3. **The permit names the tested operand by its extent**
   (§452 rule 6a). In `if (o.x > 0)` and in `if (o.run())`,
   `o` is a receiver and not the tested operand: S011. A
   parenthesized operand and the operand of `!` are the tested
   operand.
4. **A `never` value whose type has a false value has one
   diagnostic, that of §447 rule 7.** For a `never` place
   `s: string | null`, `if (s)` is S100 with the two written
   tests, and no S011. Each written test that the text names
   checks at that place. The types are a `string` and a
   string-literal alias, with each spelling of the absence. A
   numeric optional parameter keeps the S100 of the pin
   (§454.3 item 2).
5. **A `never` value whose type has no absence has one
   diagnostic, the S100 of a truth test of that type.** For
   the copy `const c = o;` of §453 rule 1, `if (c)` is S100
   ("condition must be boolean"), and no S011. The written
   test `if (c !== null)` is an S100 too (§453.3 item 1).
   *(Changed 2027-01-01 after the review: the first text named
   the two S100 as one diagnostic.)*
6. **`&&` and `||` used for their value, `&&=`, and `||=`
   with a `never` operand do not change** (§395 rule 2).
7. **The S011 text does not name a truth test as rejected.**
   The list of accepted uses in the text has the truth test
   (§395 rule 3).
8. No tier, no LIR instruction, and no runtime function
   changes. No program that `tsc` rejects changes from
   rejected to accepted. The three tiers give the same output.

### 454.2 Acceptance

- An accept entry, `js-comparable: yes`, S011 at the pin. Each
  form is a truth test of a `never` value: after a guard
  `if (!o) { return; }`; in the branch of a truth test and of
  a written test; `?:`; `!`; a statement `o && f();`;
  `o && k()` and `!o || k()` as a condition; the conditions of
  `while`, `do…while`, and `for`; both spellings of the
  absence; a class, an array, and a function type; a local, a
  field `this.f`, and a global. The value passes to a
  parameter in a branch. The golden is checked by hand and
  against `node`.
- Reject entries with their measured `tsc` header:
  a member read in the branch of the truth test (TS2339; the
  first diagnostic is at the member, and at the pin it is at
  the test); a call of a `never` function value in the branch
  (TS2349); the truth test of a `never` `string` (`tsc`
  accepts; one S100 of §447 rule 7; at the pin the first
  diagnostic is S011).
- Unit tests, each row with a stated verdict and a control of
  the same shape: rules 1 to 7; a receiver in a condition
  (rule 3) with the tested operand as its control; an operand
  in parentheses and under `!!`; the copy of rule 5 with one
  diagnostic; a value `&&` and `||=` (rule 6); the facts after
  `if (!o) { return; }` in the `never` state (a parameter use
  is accepted and a member read is S011); an optional
  parameter and a `T | undefined` local.
- A matrix as programs with `tsc`: none accepted that `tsc`
  rejects. Remove each program that fails for another cause.
  `check` and `run` of `corpus/` and `examples/` against the
  pin: the new entries only.
- The test states its cost (core principle 15).

### 454.3 Open

1. The S100 of rule 5 has the text of the pin for a type with
   no absence. For a class copy `c`, each correction that it
   shows (`n !== 0`, the null test) is S100. `tsc` accepts
   `if (c)`. The cause is §453.3 item 1. The same S100 is at
   `if (k() ? o : o)`, `if (id(o))`, and `if (o ?? new A())`.
   Contrived.
2. A numeric optional parameter in the `never` state,
   `if (n === undefined) { if (n !== undefined) { if (n) {} } }`,
   has one S100 with the example `n !== 0` and not the text of
   §447 rule 7. The example checks at that place. The pin is
   the same. Contrived.
3. `for (o && k(); false; ) {}` is S011 and S100; `tsc`
   accepts. The pin is the same (§447.4 item 2). Contrived.
4. `const v = o ? o : null;` in the `never` state is S011;
   `tsc` accepts (§453.3 item 2).
5. The unit module has no row for a method receiver
   (`if (o.run())`), for a call and an element read in the
   branch, and for the second test that the S100 of rule 4
   names. The row `const v = o && true;` has no control and
   does not assert its count of diagnostics (two). The
   reviewer ran each missing row: each has the verdict of
   this contract.

### 454.4 Amended sections

- §395 rule 1: a truth test of rule 1 here is a use at a
  declared type.
- §453.3 item 2: the truth test is closed.

### 454.5 Phase Review

*(Added 2027-01-01.)* One round and one review, by a fresh
reviewer on the tree against `6316f341`.

- Round 1: the permit of the tested operand is a set of
  `never` keys (start and end, §452 rule 6a). The matrix of
  the coding agent: 9,968 programs that fail for no other
  cause; none accepted that `tsc` rejects; 2,640 accepted,
  each with the output of `node`; 20 of them equal on the
  ship tier.
- Review: CRITICAL 0, MAJOR 0, MINOR 4 (§454.3 items 1, 2, 3,
  and 5). 775 programs and 45 corpus files. None accepted that
  `tsc` rejects; none rejected that the pin accepts; no output
  differs from `node`. A member read, a call, and `id(o).x`
  stay S011 after a guard, in the `else` branch, after a loop,
  and in the right operand of `&&` and `||`. No receiver, call,
  or element read got the permit. 70 programs with ordinary
  truth tests and 45 corpus files of §378 to §452: the text
  and the output equal the pin, apart from the S011 sentence.
  The reviewer found no second check of a permitted extent
  outside a truth test; that part is by reading the code.
- `check` and `run` of 1,563 files of `corpus/` and
  `examples/` against the pin (coding-agent report): the four
  new entries only; 43 reject entries change in the S011
  sentence.
- `check` over `corpus/accept`, medians of five: 5.066 s at
  the pin and 5.049 s. The new unit tests take 0.04 s.
- Not run by the review: the ship tier, the interpreter as a
  separate run, a Worker, a function of a host header, a
  `never` descriptor member. The gate runs `a640` on each
  tier.
- Gate, on the tree of round 1, with no other process:
  `gate full 6316f341e2f9f276beeee6cb72b7e5b6e773b03b dirty:18 debug 4951/0/10 release 4928/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
  Linux and Windows: not run.
