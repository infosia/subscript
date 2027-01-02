<!-- §460 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 460. The `undefined` spelling in a logical assignment, a switch label, and a class index signature

*(Added 2027-01-02.)* Origin: §455.3 items 3 and 4; §458.3 items
3 and 5; backlog item 111.

Problem, measured at `ad098f4a` with the release CLI, `tsc`, and
`node`. `gu(n)` has the result `A | undefined`; `su(n)` has the
result `string | undefined`.

| Form | `ad098f4a` | `null` twin | `tsc` | `node` |
|---|---|---|---|---|
| `y &&= undefined`, `y \|\|= undefined`, `y ??= undefined` for a local `y: A \| undefined` | S012 | runs | accepts | runs |
| the same for an element `xs[0]`, a field `h.f`, and a module variable | S012 | runs | accepts | runs |
| `y &&= gu(0)` | runs | runs | accepts | runs |
| `switch (s) { case undefined: … case "a": … }` for `s` of `su(n)` | S100 and S012 | runs | accepts | runs |
| the same with the `undefined` label after `default`, and with a field as the subject | S100 and S012 | runs | accepts | runs |
| `[i: i32]: A \| undefined` in a class with the matching `get` and `set` | S012 | runs | accepts | C10 |

Each row is a position where §458 rule 1 gives the `null` twin a
legal form and the `undefined` spelling has none. JavaScript
gives `undefined` no behaviour of its own in these positions:
each operator tests the value, a label compares with `===`, and
a class index signature calls the declared accessor (C10).

### 460.1 Rules

1. **Logical assignment.** The right operand of `??=`, `||=`,
   and `&&=` is a contextual position of the `undefined` token
   (§458 rule 7) when the type of the place has the `undefined`
   spelling at its top level. The verdict, the result, and the
   narrowing facts are those of the `null` twin with the token
   `null`. This holds for each place that §199 permits.
2. **Switch subject.** A subject of the type
   `string | undefined` is legal. Its labels are string
   literals and the token `undefined`. The rules of §428 for a
   subject `string | null` apply, with `undefined` in the place
   of `null`: the selection, fall-through, the duplicate label
   check, the narrowed type in each clause, the type after the
   `switch`, and the end of the flow. §428.1 rule 1 changes
   for this type.
3. **The label has the spelling of the subject.** A label
   `null` on a subject with the `undefined` spelling is
   rejected, and a label `undefined` on a subject with the
   `null` spelling is rejected. `tsc` accepts each, and
   JavaScript never selects the clause; the two spellings have
   one representation, so an accepted label selects it. The
   diagnostic names the label that the subject needs.
4. **Other subjects do not change.** A subject `A | undefined`
   of a class and a subject `i32 | undefined` keep the verdict
   of the `null` twin. A string-literal alias has no
   `undefined` twin (§455).
5. **Class index signature.** The value type of a class index
   signature can hold the `undefined` spelling where the `null`
   twin is legal. The `get` result and the `set` value have the
   same type with the same spelling (§58). A read, a write, a
   compound write, and a logical assignment through the
   signature are those of the `null` twin. A class that crosses
   the host boundary keeps the rule of §455 for the boundary.
6. **No tier changes.** The checker erases the spelling before
   the HIR. The emitted C of each program that checked at the
   pin is equal to the pin.

### 460.2 Acceptance

- Accept entry `a648-undefined-logical-assignment-and-switch`,
  `js-comparable`. It has rule 1 for a local, an element, a
  field, and a module variable with each operator, and a use
  of the narrowed place after it. It has rule 2 with the
  `undefined` label first, last, and after `default`, with
  fall-through, and with a narrowed use of the subject in a
  clause. Each line of the golden comes from a value that the
  program computes.
- Accept entry `a649-undefined-index-signature`, not
  comparable, C10. It has a read of a hit and of an absence, a
  write of a value and of the token, `?.`, `??`, and a logical
  assignment through the signature.
- Reject entries: a label `null` on a subject
  `string | undefined`, and a label `undefined` on a subject
  `string | null`. Each header states what `tsc` does.
- Each accept entry is Red at `ad098f4a`.
- Unit tests: rule 1 for each operator and each place with the
  `null` twin; rule 3 in both directions with the accepted
  label as the control; rule 4; rule 5 with a `get` whose
  spelling differs as the rejected control.
- The three tiers give the goldens of `a648` and `a649`.
- Each new accept of a matrix (position × place or subject ×
  type) checks with `tsc`. Each comparable one is equal to
  `node`.

### 460.3 Open

1. After `x &&= undefined` the place has no absence fact:
   `x?.n`, `let y = x; y = g(1);`, and
   `if (x !== undefined) { x.n }` check, and `tsc` rejects each
   (TS2339, TS2322). The `null` twin is equal at the pin. A
   plain store `x = undefined` gives the fact. The output is
   equal to `node`. Contrived.
2. A subject that a test narrows to the absence is accepted:
   `if (s === undefined) { switch (s) { case "a": … } }`, and
   a `const s: string | undefined = undefined` subject. `tsc`
   gives TS2678 for the string label. The `null` twin is equal
   at the pin. The output is equal to `node`. Contrived.
3. A second `case undefined` is accepted, as a second
   `case null` is at the pin. `tsc` accepts. The measured
   program has a subject with a value; its output is equal to
   `node`.
4. A subject `A | undefined` of a class, `i32 | undefined`,
   and `T | undefined` of a type parameter stay rejected, as
   the `null` twins are (rule 4). `tsc` accepts each.
5. `x ??= (c ? null : g())` is S100 at the pin, and the
   `undefined` twin runs. The `null` form is the open one.
6. Not checked by a review: the interpreter as a separate run,
   a reload, a Worker message, a mirror class of a bound
   header, and an import across modules.

### 460.4 Amended sections

- §428.1 rule 1: a subject `string | undefined` is legal (rule
  2). `r672` and `r673` pinned that rejection and are retired;
  `a648` has their forms.
- §455.3 items 3 and 4 and §458.3 items 3 and 5 close.
- §458.1 rule 7: the right operand of a logical assignment and
  a `case` label are positions of the token (rules 1 and 2).
- `collisions.md` C7 (rule 3) and C10 (`a649`).

### 460.5 Phase Review

*(Added 2027-01-02.)* Four rounds and one review, by a fresh
reviewer on the tree against `826e7fb0`.

- Round 1 stopped at its stop condition: the first `a648` read
  a member after `x &&= undefined`, and `tsc` rejects that
  read. The `null` twin has the same pair of verdicts at the
  pin (open item 1), so rule 1 holds and no code changed. The
  stop condition of the handoff did not exclude a difference
  that the `null` twin has.
- Round 2: the three rules, in the checker only. Matrices of
  372 programs: each new accept checks with `tsc`, each
  comparable one is equal to `node`, and each verdict is equal
  to the `null` twin. The 577 accept entries that run at the
  pin give the output and the emitted C of the pin. Two reject
  entries, `r672` and `r673`, pinned the rejection that rule 2
  removes; the contract did not name them.
- Round 3: the retirement, their forms in `a648`, the file
  names of `r777` and `r778`, and four texts.
- Review, on the tree of round 3: CRITICAL 0, MAJOR 0, MINOR 9.
  5,028 program files with the pin CLI, the new CLI, and
  `tsc`; each accept on the dev tier and in `node`; about 480
  on the ship tier. No output differs from `node`. No path
  lets a label of one spelling select on a subject of the
  other. No file under `codegen/` or `runtime/` changed; 95 of
  95 compared accept entries emit the C of the pin. MINOR: a
  second diagnostic for the label of a rejected subject; three
  texts; a slot kind with no reader; two tests with no control
  that can fail; open items 1 and 2; records of `specs/`.
- Round 4: one diagnostic for a rejected subject; the texts;
  `TypeSlot::IndexSignature` is gone; the controls. No verdict
  changes against round 3 in 1,594 entries; the first
  diagnostic changes in `r117`, `r641` (the S012 list of
  positions), `r777`, and `r778` (C7). No review ran on the
  tree of round 4.
- Gates: `gate full 826e7fb06bf3624a1ba6c6ff41248bdb17d68513
  dirty:22 debug 4994/0/10 release 4971/0/10 skips 2/0 clippy
  5/10/12 goldens-moved 0 exit 0` (round 3);
  `gate full 826e7fb06bf3624a1ba6c6ff41248bdb17d68513 dirty:29
  debug 4996/0/10 release 4973/0/10 skips 2/0 clippy 5/10/12
  goldens-moved 0 exit 0` (round 4).
- The gate did not run on a Linux host or on a Windows host.
