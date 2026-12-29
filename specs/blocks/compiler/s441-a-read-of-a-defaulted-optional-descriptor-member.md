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
   is each use of `o.name` that takes the value; `o.name += e`
   and `o.name++` are reads. The diagnostic is S100. It names
   the member, states that `tsc` reads `T | undefined` there,
   and shows `o.name ?? …`.
2. **The positions that take the read:**
   - a span of a template;
   - an operand of `===`, `!==`, `==`, or `!=`;
   - the left operand of `??` (rule 3);
   - the test of `if`, `while`, `do`, `for`, and `? :`, and
     the operand of `!`, for a `boolean` member;
   - the left operand of `||`, for a `boolean` member;
   - an operand of `&&`, or the right operand of `||`, only
     where that expression is itself a test or an operand of
     `!`, `&&`, or `||` in a test;
   - an operand of `+` whose other operand is a `string`, for
     a `string` member;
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
   object (Q33). If `T` is nullable, the rule for a nullable
   left operand stays: `e` evaluates if the member is `null`.
4. **The rule is a default.** A position that the checker adds
   later rejects the read until rule 2 names it. The checker
   has one place that decides the rule; a consumer of a
   position of rule 2 states that it takes the read.
5. **A store is not a read.** `o.name = e` stays.
6. **No other member changes.** A required member (`name!: T`),
   an absence-capable member (`name?: A` with no initializer;
   `collisions.md`, the Q32 revision R16), and a member of a class that is not a descriptor
   keep each verdict.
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
- The member read is the one place that decides rule 1. A
  read of a defaulted optional member with no permit for its
  own span is rejected. A permit is for one span; an operand
  of the permitted expression has none.
- A test (`if`, `while`, `do`, `for`, `? :`, `!`) writes a test
  permit. `&&` and `||` that hold a test permit write a test
  permit for each operand. `||` with no permit writes a value
  permit for its left operand only.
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
- A test of a member that is not a `boolean`.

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
   the checker's expression walk against a member of each of
   the six types. For each program: the verdict here, and the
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
