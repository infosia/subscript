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
