<!-- §439 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 439. An initializer holds a stored operand

*(Added 2026-12-29.)* Origin: backlog item 91; the measurement
round M91 (`specs/tracking/m91-initializer-prefix.md`). Owner
decision, 2026-12-29: accept the forms with one HIR expression;
the rejection of §438 rule 1 goes.

Problem, measured at `5aefbb6d`. `gns(): string | null` is a
function; `m` is a `Map<string, string>`. `tsc` accepts each
row and `node` runs it.

| Program | subscript |
|---|---|
| `const G: string = gns() ?? "d";` at the top level; `let` too | S100 |
| `const G: string = m.get("a") ?? "none";` at the top level | S100 |
| `class C { v: string = gns() ?? "d"; }`; a static field too | S100 |
| `function f(v: string = gns() ?? "d")`; a method, a constructor, a generator, an `async` function, a lambda | S100 |
| `switch (s) { case gns() ?? "d": … }` | S100 |
| `const n: i32 = gx().push(1, 2);`, `const r: boolean = (gb().b \|\|= true);` at the top level | S100 |
| The same expressions in a local declaration, a `return`, an argument | run |

The checker stores an operand that is not a place in a
synthetic local, and it declares the local in the statement
list before the statement that owns the expression (§82.1
rule 3). An initializer and a case label have no statement
list. The form of the initializer cannot carry the fact that
its consumer needs (principle 8).

### 439.1 Rules

1. **One HIR expression holds a prefix.** `Prefix { statements,
   value }` runs the statements in order and then gives the
   value. Its type is the type of the value. A local that a
   statement declares is in scope for the later statements and
   for the value. The scope ends with the expression.
2. **An initializer and a case label give a `Prefix`.** If
   the expression of one of the records below needs a stored
   operand, the record holds a `Prefix` with the declarations
   of the stored operands. The checker reports no diagnostic
   for the stored operand. No other owner makes a `Prefix`.

   | Record | Source form |
   |---|---|
   | `Global.init` | a module `const` or `let`; a static field |
   | `Field.init` | an instance field; a descriptor member |
   | `Param.default` | a parameter default of a function, a method, a static method, a constructor, a generator, an `async` function, a generic function, and a lambda |
   | `SwitchCase.test` | a case label |

3. **The statements run where the initializer runs.** A stored
   operand evaluates one time for each evaluation of the
   initializer, in source order.

   | Source form | The stored operand evaluates |
   |---|---|
   | Module binding, static field | one time, in the order of the module initializer |
   | Instance field | at each construction, in field order; a field reads an earlier field |
   | Parameter default | at each call that omits the argument, and at no other call; a default reads an earlier parameter |
   | Generator and `async` function default | at the call, not at the first step |
   | Case label | each time the compare chain reaches the label |

4. **Each consumer of HIR reaches the statements.** A function
   that reads or changes HIR reads or changes the statements
   of a `Prefix` and its value. A function that holds the names
   in scope reads a `Prefix` as a block (rule 1). A pass that
   prepares the statements of a function body for the lowering
   prepares the statements of a `Prefix`.
5. **The rules of an initializer hold in the statements.** The
   module effect scan (§67) reads the statements. A read of a
   later module binding through a function, and a read of a
   later field through `this`, keep their rejections.
6. **The lowering is the statements and then the value**, in
   the LIR function that holds the initializer. No LIR
   instruction and no runtime function is new.
7. **The two rejections go.** The rejection sites
   `InitializerNonPlaceOptionalReceiver` and
   `InitializerPushSyntheticLocal`, their texts, and the two
   divergence entries are deleted. No program reaches them.
8. No hidden cost (principle 16): each evaluation is one that
   the source shows.

### 439.2 Rules that this section withdraws

- §82.1 rule 3, the sentence on an initializer that has no
  statement list; §82 rule 11, its last sentence.
- §438 rules 1 and 2. §438 rule 3 holds. The reject entries
  `r708` to `r713` go; their programs run.
- §199 rule 5, §201 rule 4, and the paragraph of §82 on the
  place of a prefix: each sentence on an initializer or a case
  test that rejects.

### 439.3 Not in this section

- `ExprKind::Seq` holds expressions only and does not change.
- The descriptor rule: a descriptor member default runs as the
  decided rule states, and `node` differs there.
- A stored operand in a position that is not in the table of
  rule 2.

### 439.4 Acceptance

1. Accept entries with a `js-comparable` header, each S100 at
   the pin, each with the output of `node`:
   a. module `const` and `let`, and a static field, with
      `??` on a call, `?.` on a call, `Map.get(…) ?? …`, a
      `push` with two arguments, and `||=`;
   b. an instance field: two constructions in one function, a
      construction in a loop, a construction in a module
      initializer and in an array literal, a field that reads
      an earlier field, a field of a generic class;
   c. a parameter default of each kind of rule 2, with a call
      that omits the argument and a call that gives it; a
      default that reads an earlier parameter; a lambda in a
      module `const` and in a function;
      `m.get("a") ?? "d"` in a lambda default;
   d. a case label, with a chain that stops at the first
      match; a `switch` in a loop and in a generator.
   Each entry prints a counter of the calls of the stored
   operand.
2. The reject entries `r708` to `r713` are deleted with their
   rows. No test and no record names the two rejection sites.
3. A matrix that the coding agent runs outside the test suite:
   the 11 expressions of M91 in each kind of rule 2 and in a
   lambda in a function, a lambda in a field initializer, and
   a descriptor member. Each program has one output in the
   three tiers, and the output of `node` apart from the
   descriptor programs. No internal error.
4. A test in the three tiers for the count and the order of
   rule 3. The test states its cost.
5. A unit test with a firing control: a prefix that reads a
   later module binding through a function is rejected as the
   same initializer with a place operand is; the same for a
   later field through `this`.
6. A hot reload test: a module `const` and a parameter default
   hold a stored operand; an edit of the default applies at
   the next call, and the module state keeps its value.
7. The report of the coding agent lists each function over
   `hir::Expr` or `hir::Stmt` that has a wildcard arm or that
   does not use `children`, with how it reaches the statements
   of a `Prefix`.
8. No program of `corpus/` and `examples/` changes its verdict
   or its output, apart from the entries of items 1 and 2. The
   emitted C of each accept entry that is not new is
   byte-equal.
9. The check time of `corpus/` and `examples/` is reported
   against the pin.
10. `tools/gate.sh full`: exit 0.

### 439.5 The form

- `FnCtx::with_synthetic_expression` (`check/function_context.rs`)
  is the one entry for an initializer and a case label. Its body
  gives an expression, and it gives the expression, in a `Prefix`
  if the prefix is not empty. It gives no prefix back.
  `with_synthetic_owner` takes the other owner kinds only; its
  kind type cannot name an initializer or a case label. Eight
  call sites use the expression entry.
- A lambda default that a call site copies: the pass that
  prepares the types of a body (`hir/spelling.rs`) reads the
  copy. Before, `m.get("a") ?? "d"` in a lambda default stopped
  the build (`Nullable(Str, Undefined)` against `Nullable(Str)`).
- The scopes: `ModuleEffectScanner`, the capture pass, the
  narrowing pass, `receiver_capture`, `trap_sites`, and the LIR
  passes `default_locals` and `address_taken` read a `Prefix` as
  a block.
- `SyntheticUse`, the two rejection sites, their witness rows,
  and the two divergence entries are deleted.
- Accept: `a611` to `a614`. Each is S100 at the pin (31, 5, 9,
  and 11 errors). The reject entries `r708` to `r713` are
  deleted.

### 439.6 Open

*(§440 closed items 2 and 3. §441 closed item 6.)*

1. Acceptance item 7 is not complete. The coding agent read 48
   of about 140 functions that have a wildcard arm on the
   expression kind or that walk by hand; the review read the
   walkers of 21 files. Neither found a defect. No check at the
   build reports a walker that does not reach the statements of
   a `Prefix`.
2. `const L = (a: string, b = wrap(a)) => a + b;` at the top
   level stops the build (a default with no annotation that
   calls a function, in a lambda with an inferred result). At
   the pin too. A stored operand in the default was S100 at the
   pin and reaches the same stop now (backlog item 92).
3. A local lambda whose default calls another local lambda that
   has a default with a capture stops the build. At the pin
   too; the same change of reach (backlog item 93).
4. No test reads the scope of a `Prefix` in `trap_sites` and in
   `receiver_capture`; the review read the code and ran
   programs.
5. `with_synthetic_owner` gives a prefix that a caller can drop
   with `.0`; no call site does.
6. A read of a defaulted optional member of a `@Descriptor`
   class as its type (`use(a.v)` for `v?: string = "d"`) is
   accepted; `tsc` gives TS2345. At the pin too, with no stored
   operand (backlog item 94).

### 439.7 Phase Review

Four rounds of the coding agent and one review, of round 2:
CRITICAL 0, MAJOR 0, MINOR 6 from this section. The first try
of round 1 stopped at the owner API, as the handoff asked: the
generic owner function took a result with no expression, and
the type did not forbid an initializer with such a result. The
second try split the function.

- The matrix of round 1: 208 programs, 11 expressions in 17
  kinds of initializer. 206 run with one output in the three
  tiers, 2 have the rejection of another rule, none stops the
  build. `node` differs for the 12 descriptor programs only.
- The review: 204 programs; 127 that the new build accepts ran
  in the dev tier, the ship tier, and `node`. Closures, `await`
  and generators around a construction and a `switch`, nested
  prefixes, string-literal aliases, value classes, `using`,
  JSON, one worker, W002 and W004, and the trap positions gave
  the output of `node` or of the local form. 22 programs of
  rule 5 keep their rejection. Items 2 and 3 of §439.6 are the
  two stops that it found; each has a control with no stored
  operand that stops at the pin.
- `check` of 1,496 files of `corpus/` and `examples/`: the
  output equals the pin apart from `a611` to `a614`. The
  emitted C of 484 accept files is byte-equal; 80 files do not
  emit alone in either build.
- The check time of those files: 5.66 s at the pin and 5.74 s
  (median of three).
- MINOR 1: one comment stated the deleted rule. MINOR 2: code
  with no reader (`SyntheticUse`, an unused parameter, two
  owner kinds that no code told apart). MINOR 3: §199, §201,
  and §82 held three sentences on the rejection; the contract
  did not name them. MINOR 4: a test repeated two rows of
  another. MINOR 5: no test of a warning through a `Prefix`
  and of a descriptor member. Round 3 closed 1, 2, 4, and 5;
  this commit closes 3. MINOR 6 is §439.6 items 4 and 5.
- A test of round 2 ran the four entries in the three tiers
  again (1.85 s); the corpus harness does that. The planner
  deleted it before the gate.

No review read round 3: it deleted code with no reader and
added two tests. `check` of 1,490 files gives equal output
before and after round 3.

The review did not run the interpreter and the hot reload;
the corpus harness and the reload test of acceptance item 6
(0.07 s) cover them. The unit tests of acceptance item 5 cost
0.03 s.

Gate: `gate full b0f9fa56ed4751a089d9b467a551c9c94c7c7060 dirty:77 debug 4821/0/10 release 4798/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0`. The Linux and Windows gates did not run.
