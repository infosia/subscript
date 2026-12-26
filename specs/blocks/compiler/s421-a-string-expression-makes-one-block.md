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
