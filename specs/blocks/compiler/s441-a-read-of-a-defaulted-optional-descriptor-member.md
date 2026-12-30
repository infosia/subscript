<!-- §441 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 441. A read of a defaulted optional descriptor member

*(Added 2026-12-29.)* Origin: backlog item 94; the review of
§439 (§439.6 item 6). Owner decision 2026-12-29: the checker
rejects each read that `tsc` rejects, and `a.v ?? x` is
accepted. The measurement is
`specs/tracking/m94-descriptor-optional-reads.md`.

Problem, measured at `c36bc75f`. `v?: string = "dv"` and
`n?: i32 = 3` are members of a `@Descriptor` class, and `a` is
an object of it.

| Program | Here | `tsc` |
|---|---|---|
| `us(a.v)`, `const s: string = a.v` | runs | TS2345, TS2322 |
| `a.n + 1`, `a.v.length`, `a.inn.k` | runs | TS18048 |
| `us(a.v ?? "x")` | S100 | accepts |

`tsc` reads the member as `string | undefined`. The checker
reads it as `string`, because a literal that omits the member
takes the default (Q33). An accepted program that `tsc`
rejects is against invariant 5. 21 forms of the note have the
defect.

A scalar has no `undefined` form in this language (note part
D). The rule is therefore on the position of the read, and the
type of the read stays the type of the member.

### 441.1 Rules

1. **A read of a defaulted optional member is rejected, unless
   its position is in rule 2.** A defaulted optional member is
   a member `name?: T = expr` of a `@Descriptor` class. A read
   is each use of `o.name` that takes the value; `o.name += e`,
   `o.name++`, `o.name &&= e`, `o.name ||= e`, and
   `o.name ??= e` are reads. A binding pattern that names the
   member (`const { name } = o;`, a parameter pattern, a
   pattern of `for…of`) is a read with no position of rule 2.
   A link of an optional chain that a later link consumes
   (`o?.name.length`) is such a read too; the last link has the
   position of the chain. The diagnostic is S100. It names
   the member, states that `tsc` reads `T | undefined` there,
   and shows `o.name ?? …`.
2. **The positions that take the read:**
   - a span of a template;
   - an operand of `===`, `!==`, `==`, or `!=`;
   - the left operand of `??` (rule 3);
   - the test of `if`, `while`, `do`, `for`, and `? :`, and
     the operand of `!`, for a `boolean` member and for a
     nullable member of a type with no false value (§448
     rule 2);
   - the left operand of `||`, for a `boolean` member;
   - the left operand of `&&` and of `||` in a statement
     place, as a test (§448);
   - an operand of `&&`, or the right operand of `||`, only
     where that expression is itself a test or an operand of
     `!`, `&&`, or `||` in a test;
   - an operand of `+` whose other operand is a `string` and
     is not itself such a read, for a `string` member;
   - the discriminant of a `switch` that has a `default`
     clause (with no `default`, `tsc` keeps the path of
     `undefined`: TS2366 or TS2454 after the cases of each
     alias member);
   - an argument for a parameter that has a default;
   - the initializer of an optional member in a descriptor
     literal.
   Parentheses do not change a position.
3. **`o.name ?? e` is accepted.** `e` checks against `T`. The
   type of the expression is `T`. The value is the member, and
   `e` does not evaluate: the member holds a value in each
   object (Q33). The expression is a value and not the place
   `o.name`: no fact of a place goes through it. If `T` is
   nullable, the rule for a nullable
   left operand stays: `e` evaluates if the member is `null`.
3a. **A permitted read does not prove that another operand
   is not `undefined`.** In `x === o.name`, the test gives no
   fact for an `x` that can be `undefined`: `tsc` reads the
   member as `T | undefined`. An `x` of the type `U | null`
   takes the fact as before, because `null` is not in that
   type.
3b. **A store through `(o.name ?? e)` on a value is
   rejected**, as a store through each value that no place
   holds (`(o.pos ?? d).x = 5` with a value-class member, an
   element store with a `FixedArray` member). A store through
   a reference-class or descriptor member reaches the object.
4. **The rule is a default.** A position that the checker adds
   later rejects the read until rule 2 names it. The checker
   has one place that decides the rule; a consumer of a
   position of rule 2 states that it takes the read.
5. **A store is not a read.** `o.name = e` stays.
6. **No other member changes.** A required member (`name!: T`),
   an absence-capable member (`name?: A` with no initializer;
   `collisions.md`, the Q32 revision R16) in an expression, and a member of a class that is not a descriptor
   keep each verdict.
6a. **A binding pattern that names an absence-capable member
   is rejected**, as the expression `o.name` is in a position
   with no presence test. The pattern was accepted, and the
   program stopped where the literal omitted the member.
7. **`node` differs for `o.name ?? e`** where the literal
   omits the member: `node` gives `e`. That is the descriptor
   rule of Q33 (`collisions.md` C7), and a descriptor entry is
   not `js-comparable`.

### 441.1a The form

The checker's member read had no fact about the position that
consumes it. The form carries that fact as follows.

- The checker holds a set of permits. A permit is the span of
  one operand and a kind: a value, or a test.
- The consumer of a position of rule 2 writes the permit for
  its operand before it checks the operand. It looks through
  parentheses, so that the span is the span of the member
  read.
- The member read is the one place that decides rule 1: the
  function that each consumer calls to read a member holds the
  decision, so a consumer cannot take the value with no
  decision. A read of a defaulted optional member with no
  permit for its own span is rejected. *(Changed 2026-12-29
  after the review of round 2: the decision was at two callers
  of that function, and a binding pattern and a chain link read
  the member through other callers.)*
- The member read writes into the check record, by the
  position of the read, that the operand is such a read. The
  equality rule (rule 3a) and the `+` rule read that fact by
  the position of their operand. They do not derive it from
  the type or from the kind of the HIR node: a conversion
  around the read keeps the position and changes the kind. A permit is for one span; an operand
  of the permitted expression has none.
- A test (`if`, `while`, `do`, `for`, `? :`, `!`) writes a test
  permit. `&&` and `||` that hold a test permit write a test
  permit for each operand. `||` with no permit writes a value
  permit for its left operand only.
- `&&` and `||` in a statement place write a test permit for
  the left operand (§448).
- A test permit takes a `boolean` member and a nullable
  member of a type with no false value (§448 rule 2).
- A call writes a value permit for an argument only if the
  parameter of the resolved callee has a default.
- A `switch` writes a value permit for its discriminant only
  if it has a `default` clause.
- `??` writes a value permit for its left operand, and then
  reads from the checked operand that it is such a member.

### 441.2 What stays rejected

These pass `tsc` and stay rejected. Each has `o.name ?? e` or
a comparison in its place.

- `o.name!`, `o.name as T`, `o.name ??= e`.
- `o.name === undefined`, and a read after such a test.
- `o.name?.m`.
- A declaration with no annotation: `const s = o.name;`.
  `tsc` gives `s` the type `T | undefined`, and this language
  has no such type for a scalar.
- A test of a member that is not a `boolean` and not a
  nullable member of a type with no false value (§448).
- A read after a store or a test of the same member:
  `o.name = e; f(o.name)`, `if (o.b) { g(o.b); }`. The rule is
  on the position; no flow fact changes it.
- `s += o.name`, an argument for a parameter `s?: T`,
  `case o.name:`, a store `p.name = o.name`, and a read that
  is the whole body of a lambda.
- A permitted position in a value position: `` `${o.b && x}` ``,
  `c ? o.name : e` in a template.
- `o.name ?? p.name ?? e` with no parentheses; write
  `o.name ?? (p.name ?? e)`.
- `"p" + o.al` for an alias member.
- An argument in a call of a lambda value whose parameter has
  a default: `const g = uo; g(o.name)`.

The list is not total. The rule is that a position outside
rule 2 rejects; the matrix of §441.3 item 3 guards the other
direction only.

### 441.3 Acceptance

1. Accept entries, Red at the pin (S100 for each `??`): the
   positions of rule 2 for a `string`, an `i32`, a `boolean`,
   an alias, a nested descriptor, and an array member; `??`
   in an argument, a typed declaration, a `return`, a
   template, a receiver (`(o.inn ?? d).k`), an operand of
   arithmetic, and a `switch`; a right operand with an effect
   that does not occur; a nullable member where the right
   operand evaluates. Each has a hand-checked golden.
2. Reject entries, one for each row of part A of the note
   that is a separate position: an argument, a typed
   declaration, an assignment, a declaration with no
   annotation, a `return`, an array element, arithmetic, a
   compound assignment, an index, a receiver, an iteration,
   and a read after a `null` test. Each header states the
   measured `tsc` code. Each runs at the pin.
3. A matrix in a test, with its cost: each position kind of
   the checker's expression walk against a member of each
   type (the six of the note, a value class, and a
   `FixedArray`). For each program: the verdict here, and the
   verdict of `tsc` from a committed record. No program is
   accepted here and rejected by `tsc`. A control with a
   required member of the same shape is accepted.
4. A unit test for rules 3, 4, 5, and 6, each with a control.
5. No entry of `corpus/` and no file of `examples/` changes
   its verdict or its output, apart from the new entries. If
   one does, the round reports it and stops.
6. The three tiers give one output for each accept entry.
7. `tools/gate.sh full`: exit 0.

### 441.4 Not in this section

- A type `T | undefined` for a scalar.
- A narrowed read after `=== undefined`.
- A warning for the right operand of rule 3.
- A method call on `(o.name ?? e)` of a value class. It
  changes a copy with no diagnostic, as `mk().bump()` does.

### 441.5 The form in the code

- `check/descriptor_read.rs` holds the decision. The shared
  member read (`member_on`) calls it, so each caller has it: an
  expression, a binding pattern, a chain link, a compound and
  a logical assignment, a callable member, a constrained
  receiver.
- The permits are a map by position. The decision writes the
  position of each permitted read into the check record, and
  `+`, `??`, and the equality narrowing read it there.
- `o.name ?? e` is a `Seq` around the member. The class of a
  write root has no exception for a `Seq`.
- Accept: `a618` to `a620`. Reject: `r714` to `r731`.
- `compiler/tests/descriptor_read_matrix.rs`: 2,384 programs
  since §448 (2,106 before it); the `tsc` record is
  `descriptor_read_matrix.tsv`, made by
  `descriptor_read_matrix_record.cjs`.

### 441.6 Open

1. A read that is rejected can have a second diagnostic for
   the same expression (`if (o.v)`, `o.n + "s"`, `o.v as T`, a
   last chain link). One is enough.
2. The diagnostic gives each of its three pieces of advice at
   each site.
3. 337 of the 479 matrix cells where `tsc` has an error cannot
   fail: `tsc` rejects the required control of 270, and this
   checker rejects the control of 67 for a rule that is not
   about the member (`<` on a type with no order, `**`, unary
   minus). The header of the test does not state the count.
4. `(p = v).x = 5` with an optional parameter `p` of a value
   class ran and is now S100 "this write changes a copy". The
   verdict equals the one for a `let`.
5. A constructor with overload signatures, where only the
   implementation has the default, takes the read as an
   argument; `tsc` has TS2345. Contrived.
6. The doc comment of `member_read_callers_require_permits`
   states two checker calls; the test makes 16.
7. `o.name ?? "k" ?? "m"` is accepted; `tsc` has TS2881. The
   same holds for a nullable local at the pin (backlog).
8. Not run by a review: the interpreter on programs outside
   the corpus, `using`, Worker messages, a descriptor of an
   interop header.

### 441.7 Phase Review

Nine jobs of the coding agent in four rounds, and three
reviews.

- Round 1, first job: stopped at principle 8. The member read
  had no fact about its consumer. §441.1a then stated the
  permits.
- Round 2: four tests of `codegen` read a member in a rejected
  position (`first.child.value`, `return d.x`); each program
  changed to `??` and keeps its assertion. The matrix job
  stopped two times: at a control that the handoff stated
  wrongly, and at `switch` on an alias member with no
  `default` (accepted here, TS2366). Rule 2 changed.
- Review 1, of round 2: MAJOR 5, MINOR 12. Each MAJOR was a
  program accepted here and rejected by `tsc`: a binding
  pattern, a chain link that a later link consumes,
  `a.v + a2.v`, an equality that removed `undefined` from the
  other operand, and a fact of a place through
  `(o.name ?? e)`. The decision was at two callers of the
  member read. The matrix of 1,520 programs had none of the
  five positions. The full gate on that tree had exit 0.
- Round 3 moved the decision into the member read.
- Review 2, of round 3: MAJOR 2, MINOR 9. The fact of a
  defaulted read came from the kind of the HIR node, and the
  string conversion of an alias operand removed it. A store
  through `(o.pos ?? d).x` on a value class went to a copy
  with no diagnostic. Rule 3a was wrong for `null`: `tsc`
  removes it, and a program that ran at the pin was rejected.
  109 `return` cells of the matrix were in an exported `main`
  that the checker rejects for each program.
- Round 4: the fact is by position; rule 3a is for `undefined`;
  rule 3b; the permits are a map (`check` of 4,000 functions:
  0.150 s at the pin, 0.370 s in round 3, 0.140 s now).
- Review 3, of round 4: CRITICAL 0, MAJOR 0, MINOR 6. 1,064
  new programs and the 946 of the earlier reviews: no program
  is accepted here and rejected by `tsc` for such a read. 448
  programs of rule 3a have no regression. `check` of 687
  accept and example files is equal between rounds 3 and 4.
  145 accepted programs give one output in the dev and ship
  tiers. The MINOR findings are §441.6 items 3, 4, 6, 7, and
  two sentences of this file.
- No review read a tree later than round 4; round 4 is the
  last tree.

Defects that the reviews found at the pin, outside the rule:
backlog items 98 to 101.

Gate: `gate full 9cc4140a79e32fe84a2594068459a93e798cbb93 dirty:60 debug 4839/0/10 release 4816/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`. The Linux and Windows gates did not run.
