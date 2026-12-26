<!-- §421 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 421. A string expression makes one block

*(Added 2026-12-26.)* Origin: backlog item 40, and the measurement
`specs/tracking/m421-string-expression-blocks.md`.

Problem, measured at `5a3a40f3`:

1. **A template makes blocks that the program cannot name.** In
   the two native tiers `` `a${i}-${name}:${x}!` `` makes 8 blocks
   for one evaluation, and `a + b + c + d + e` makes 4. One block
   is the result. The others stay until a collection. At the
   manual level they stay until the Context release.
2. **The interpreter makes one block for a template.** The tiers
   agree on the text and differ in the memory.
3. **The blocks cost time.** One block for each expression lowers
   the time of 1,000,000 evaluations of the template of item 1
   from 0.210 s to 0.101 s, and the automatic collections from 9
   to 1.

### 421.1 Rules

1. **A string expression allocates one block, or none.** A string
   expression is a template literal, or a maximal tree of `+`
   whose result type is `string`. An operand of the tree that is
   a template literal or a parenthesized `+` on strings is part of
   the tree. Each other operand is a part.
2. **A part that is not a string has no block.** The expression
   formats it into memory that is not a block of the Context. This
   covers each part type that a template accepts at `5a3a40f3`.
   The text of a template and a string literal operand have no
   block either, if the expression has two or more parts: the
   bytes come from the data of the module.
3. **The text does not change.** The result has the bytes that
   the expression gives at `5a3a40f3`, for each part type.
4. **The parts evaluate left to right, one time each,** before
   the allocation. A part that stops the program has its own
   position.
5. **An allocation failure has the position of the string
   expression.**
6. **An expression with one string part and no text returns the
   part** in the two native tiers, as at `5a3a40f3`, and
   allocates nothing. An expression with no part returns the
   block of its literal.
7. **A call in a part is a call.** Its own allocations do not
   change: `s.trim() + t` allocates for `trim` and for the sum.
8. **A string that the loop of a statement builds is not one
   expression.** `s += x` in a loop allocates at each iteration.
9. **The three tiers allocate the same count** for a string
   expression with two or more parts. The outputs are
   byte-identical, as before.

10. **The HIR carries a string expression as one node.** A tree
    of `+` on strings is a template in the HIR, so the three tiers
    lower one form. The trap site policy of the HIR gives the node
    one allocation site, at the position of the expression. The
    node of rule 6 has no allocation site. A template with no part
    keeps its one site.

### 421.2 Acceptance

1. **Red first: the count.** A test for each tier reads the live
   allocations of the Context with the collection off. For each
   form of the first table of the measurement note, N evaluations
   raise the count by exactly N (2 N plus N for the last row). At
   the pin the two native tiers fail it. State what the test costs.
2. **The text.** An accept entry prints a string expression with
   each part type of rule 2, a part with a negative number, `NaN`,
   an `f64` with an exponent, a part that is a one-code-point
   string from `for…of`, a nested template, a parenthesized sum, a
   chain of 9 parts, and parts that print in their evaluation (the
   order is in the output). The entry is green at the pin: it pins
   the text, and item 1 is the Red.
3. **Rule 4.** A trap entry: the second of three parts stops the
   program. The position is the part, and the third part does not
   evaluate.
4. **Rule 6.** A unit test or a ship test: `` `${s}` `` raises the
   count by 0.
5. The LIR snapshot moves for each entry with a chain of `+` on
   strings or a template. State each entry. The test that
   compares the allocation sites of the LIR with the policy of the
   HIR passes with no change of its rule: the policy changes
   (rule 10), and each tier has exactly the sites of the policy.
6. **Cost.** The measurement of the note, on the landed form: no
   row is slower than the pin by more than the noise of the
   harness, and the two long templates take less than 0.6 of the
   time of the pin. A note in the tracking file records it.
7. `perf-gate --gate` meets each criterion. `tools/gate.sh full`
   passes.

### 421.3 Not in this section

- `Context.free` of a string, a closure environment, or a regex
  value (backlog item 40).
- A string method that returns a new string.
- `Array.prototype.join` and `JSON.stringify`.

### 421.4 Open

1. `s += a + b` makes two blocks: the sum, and the new value of
   `s`. A compound assignment is not a tree of rule 1.
2. The interpreter returns the part of a template with one string
   part, as the native tiers do. Rule 6 names the native tiers
   only.
3. A template with two string parts and no text calls the
   concatenation of two strings in the native tiers. It makes one
   block. The measurement note has the reason.
4. No test injects an allocation failure into the interpreter for
   a template.
5. `cl` did not compile the new C form. The form uses the split
   of a long literal that the tree had before.

### 421.5 Phase Review

Eight rounds of the coding agent and two passes of a reviewer
with no context. Three rounds stopped with no change: the
contract did not name the trap site policy of the HIR (rule 10
came from that stop), a sentence of the handoff asked for a
position that no consumer reads, and one round ended with no
stated reason. The work then went in rounds of one layer each.

| Pass | Finding | Fix |
|---|---|---|
| 1 (whole change) | MAJOR 1, not from this change: the ship tier translates a C trigraph in string data. MINOR 10: the empty template had no trap site in the LIR and the comparison test exempted it; a string alias operand of `+` made a block; the accept entry did not have each part type; the interpreter count test did not have rule 6; two test files did the work of the corpus harness again; code with no use; two runtime entries in the host header; conventions; the note; a deleted measured comment. | Round D. The trigraph is backlog item 74. |
| 2 (round D only) | MINOR 4: no test injects an allocation failure into the empty template; three texts. | Round E. |

No CRITICAL or MAJOR of this section is open. Pass 1 found no
program whose text differs from the pin or between the native
tiers, the trigraph excepted. It verified the parts that an
`await`, a generator, and a collection cross.

Measured:

- `tools/gate.sh full` on the tree of round C: exit 1. Two tests
  of `cli/tests/example_hosts.rs` compared the counts that the
  example hosts print. The counts went down; round D updated the
  two goldens and the tutorial.
- `tools/gate.sh full` on the tree of round D: `debug 4674/0/10
  release 4651/0/10 skips 2/0 clippy 5/10/12 goldens-moved 4 exit
  0`. Round E added one test and changed three texts; after it
  `subscript-codegen` has 1,360 passed and `subscript-runtime`
  719, and the gate did not run again.
- The counts and the times are in the measurement note.
- `node` on `a562`: two lines differ, the least and the greatest
  `i64` and `u64` (C3).
- `tools/hygiene.sh`: exit 0.

