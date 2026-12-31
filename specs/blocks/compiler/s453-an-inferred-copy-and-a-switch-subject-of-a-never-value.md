<!-- §453 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 453. An inferred copy and a `switch` subject of a `never` value

*(Added 2026-12-31.)* Origin: backlog item 113; §452.3 item 1;
`specs/tracking/m113-uses-of-a-never-value.md`.

Problem, measured at `51949389` with the release CLI and `tsc`.
The prelude is `function use(s: string): string { return s; }`
and `W`: `let a: string | null = null;
ns.forEach((v: string): void => { a = v; });`. Each row is in
`if (a !== null) { … }`, where `tsc` types `a` as `never`
(§378 rule 8).

| Statements | Here | `tsc` |
|---|---|---|
| `const s = a; print(use(s));` | S011 | accepts |
| `const v = a ?? "d"; print(v);` | S011 | accepts |
| `switch (a) { case "f": print("F"); break; default: print("d"); }` | S011 | accepts |
| `const s = a; print(`${s.length}`);` | S011 at the copy | TS2339 at the member |
| `print(use(a));` | accepts | accepts |

A nullable `string` that a callback writes is passed on whole:
`tsc` accepts the copy and the `switch`. §395 rule 2 rejects
them because the checker has no type `never` for the binding.
A binding does not need that type: a place with the two facts
of §378 rule 8 is how the checker states `never`.

### 453.1 Rules

1. **An inferred `const` in a function, a lambda, or a block,
   whose initializer is a `never` value
   (§402 rule 1), is a place with the facts of §378 rule 8.**
   Its type is the type that the initializer has at a declared
   type. The read in the initializer is not S011.
2. **A read of that binding is a `never` value.** Each rule
   for such a read holds: §395 rules 1 and 2, §402, §452 rules
   3a and 3b, and this section. A member read, a call, and an
   element read are S011, in a lambda that captures the
   binding too. A second copy `const t = s;` follows rule 1.
2a. **The facts of the copy carry the spelling of the absence
   of their source** (`null` or `undefined`). The type of the
   copy has no absence, so the type cannot give the spelling.
   The S011 text of a read of the copy has the spelling and
   the correction of the source place (§452 rule 4).
3. **An inferred `let` stays S011.** `tsc` gives it the type
   `never`, and a later store is TS2322.
4. **A `switch` subject that is a `never` value is an equality
   operand of §395 rule 1.** The case bodies keep the state of
   the place.
4a. **A `switch` whose subject is a `never` value is not
   exhaustive by its labels.** `tsc` does not end the flow
   there. With each label of a string-literal alias and no
   `default`, the flow goes on after the `switch`: a `void`
   function checks; a function with a result needs a
   `default` or a `return` after the `switch` (`tsc`: TS2366);
   a binding that only the cases assign is not assigned
   (`tsc`: TS2454). The `switch` gets no diagnostic of its
   own: each diagnostic is the one of the flow, and it is one
   for one cause. This holds for each origin of §402 rule 1
   and for a copy. One decision gives the answer to each
   consumer of the exhaustive state (return flow, definite
   assignment, reachability, lowering). A `switch` with a
   label of the alias missing keeps the S100 of the pin.
5. **No other verdict changes.** A binding whose initializer
   is not a `never` value has the verdict of the pin. An
   annotated binding has the verdict of the pin (§395 rule 1).

### 453.2 Acceptance

- An accept entry, `js-comparable: yes`, S011 at the pin: a
  copy of a local, of `this.f`, and of a global, both
  spellings; the origins `a ?? d`, `id(a)`, and `c ? a : a`; a
  copy that passes to a parameter, a template span, a return,
  a store to a field, a second copy, a lambda that returns it,
  and a string `+`; a `switch` with literal cases and a
  `default`. The golden is checked by hand and against `node`.
- Reject entries with their measured `tsc` header. The first
  diagnostic of each is at the member read; at the pin it is
  at the copy or at the subject: a member read of a copy, a
  method call of a copy, a member read of a second copy, a
  member read in a lambda that captures the copy, a member
  read in a case body. One entry for the `let` copy: the copy
  only, which `tsc` accepts (§79 rule 4); it has the verdict
  of the pin. A unit row has the later store.
- Unit tests, each row with a stated verdict and a control of
  the same shape: rules 1 to 5; a copy in a nested block, in a
  loop body, and at the top level of a module block; a class
  place and an array place; a copy read after the branch ends
  (the binding is out of scope); a `using` binding and a `for`
  declaration (state the verdict that the pin has; no change
  is required).
- A reject entry for rule 4a (accepted by the round 1 tree;
  `tsc`: TS2366), with one diagnostic, and unit rows: the
  definite-assignment form, a copy as the subject, a `default`
  and a `void` function as the controls. The accept entry
  runs a `switch` with a `never` subject and no `default`:
  a `string` subject with a label that matches and with none
  that matches, and an alias subject with each label in a
  `void` function; dev, ship, and `node` agree on it.
  A unit test of rule 2a: the text of a member read of a copy
  of an `undefined` place and of an optional parameter names
  `undefined`, and its correction checks.
- A matrix as programs with `tsc`: none accepted that `tsc`
  rejects. `check` and `run` of `corpus/` and `examples/`
  against the pin: the new entries only.
- The S011 text of a use that `tsc` accepts does not name the
  inferred copy as rejected. Each diagnostic text that names a
  correction gives a form that checks.
- Each other accept entry keeps its golden.
  `tools/gate.sh full` passes.

### 453.3 Open

1. `const s = a; if (s !== null) { … }` is S100: the copy has
   a type with no absence. `tsc` accepts. Contrived.
2. Uses that stay S011 where `tsc` accepts
   (`specs/tracking/m113-uses-of-a-never-value.md`): a truth
   test, an element of an array literal, an element read, a
   destructuring, a spread, a `?:` with a `null` arm, a
   generic call whose result type is not its type parameter.
   The truth test needs the extent of the tested operand; the
   array literal needs one check of each element.
3. `true ? a : a` (a literal condition) is a `never` value of
   §402 rule 1; `tsc` gives it the type `string | null`.
   `const s: string = true ? a : a;` is accepted at the pin
   (`tsc`: TS2322), and `const s = true ? a : a; print(s);`
   is accepted since this section (`tsc`: TS2345). Contrived.
4. A `const` directly at the top level of a module is not in
   rule 1: `const s = g;` after
   `if (g === null) { throw new Error("n"); }` is S011, also
   with an annotation. `tsc` accepts. The pin is the same.
5. `const t: L = g; switch (t) { … }` with each label of the
   alias `L` and no `default` is accepted at the pin too
   (`tsc`: TS2366), and `const t: L = g; t.length` is accepted
   (`tsc`: TS2339): §402 rule 4 does not take a string-literal
   alias for a union. A copy reaches both, and it reaches the
   forms of §452.3 item 2. Contrived.
6. More uses that stay S011 where `tsc` accepts:
   `throw new Error(a)`, a default of a parameter, a store to
   an inferred `let`, a case label, one argument of a generic
   call with two, `xs.reduce(f, s)`. `const p = o; p ?? d` is
   S100 (item 1).
7. `switch (g as L)` for a `never` place `g` is S011; `tsc`
   accepts. The pin is the same.
8. A `never` value that a store carries to a place of the
   other spelling (§402 rule 4) gives a text with the spelling
   of the source. The correction that the text names checks.
   Contrived.
9. The flow diagnostic of rule 4a has its ordinary text
   ("not all paths return a value"); it does not name the
   `default`. The return flow and the definite assignment do
   not have the `switch` that caused them.
10. A `switch` over an alias with a `never` subject, a label
   missing, and no `return` after it gives two S100: the
   coverage of the pin and the flow. With the label added, the
   flow S100 stays (rule 4a).
11. `g ?? d` after a call that ends the non-null state of a
   field or of a global is not a `never` value here; `tsc`
   keeps it `never`. `tick(); switch (this.m ?? d) { … }` with
   each label and no `default` is accepted (`tsc`: TS2366),
   and `(this.s ?? "d").length` there is accepted (`tsc`:
   TS2339). The pin is the same. Contrived.
12. The Q32 text of `compiler/src/language_reference.rs` says
   that a `switch` over an alias with each label and no
   `default` ends the return flow. It does not state the
   exception of rule 4a.
13. A `let` that only the cases of such a `switch` assign, read
   in a later lambda, is S100; `tsc` accepts. Not run at the
   pin.

### 453.4 Sections this one amends

- §395 rule 2: an inferred `const` copy and a `switch` subject
  are accepted (rules 1 and 4).
- §452.3 item 1: the inferred copy and the `switch` subject
  close.

### 453.5 Phase Review

*(Added 2027-01-01.)* Three rounds and three reviews, each
review by a fresh reviewer on the tree against `1515b883`.

- Round 1: rules 1 to 4 in `compiler/src/check/stmt.rs`. The
  matrix of the coding agent: 1,092 programs that fail for no
  other cause; none accepted that `tsc` rejects; 617 newly
  accepted, each with the output of `node`.
- Review 1, on the tree of round 1: CRITICAL 0, MAJOR 2. About
  1,800 programs. The copy stays `never` in each use, capture,
  and position (374 cells of 17 places and 22 uses: none
  accepted that `tsc` rejects); 276 programs with no `never`
  place: no difference from the pin. MAJOR 1: a `switch` over
  a string-literal alias with a `never` subject, each label,
  and no `default` ended the return flow (`tsc`: TS2366). The
  contract and the first matrix had no alias subject. MAJOR 2:
  the S011 text of a copy of an `undefined` place named `null`
  and a correction that is S012. Rules 2a and 4a followed.
- Round 2 gave rule 4a an S100 at the `switch`. Review 2, on
  that tree: CRITICAL 0, MAJOR 0, MINOR 9. 5,580 cells and 224
  programs of `switch` forms: none accepted that `tsc`
  rejects; 4,012 cells with no `never` subject: text and
  output equal the pin; of 170 corrections that a text names,
  167 check, and 3 have the text of another rule. The review
  found that the S100 rejects a `switch` in a `void` function
  that `tsc` accepts, from a site that states that `tsc`
  rejects. Round 3 gave rule 4a its present form (no
  diagnostic at the `switch`), made each `match` on
  `NullSource` total, and added the rows of `a639` that run
  the unmatched arm.
- Review 3, on the tree of round 3: CRITICAL 0, MAJOR 0, MINOR
  3 (§453.3 items 10 to 12). 1,344 cells and 37 programs of a
  `switch` with no `default`: none accepted that `tsc`
  rejects, apart from item 11. Each accepted cell that runs
  equals `node`, with a label that matches and with none. 240
  `switch` programs with no `never` subject: text and output
  equal the pin. 120 programs with copies and no `switch`: the
  text of round 2 and of round 3 is equal. No consumer reads a
  `switch` with a `never` subject as exhaustive from its
  labels.
- `check` and `run` of 1,574 files of `corpus/` and
  `examples/` (coding-agent report): against the pin, `a639`
  is accepted and `r752` to `r756` have their first S011 at
  the member read; `r757` has the verdict of the pin; `r758`
  is accepted by the tree of round 1 and S100 at the end. No
  other verdict or output differs.
- `check` over `corpus/accept`, one process for each file,
  medians of five after round 1: 8.130 s at the pin and
  4.454 s; the two numbers are from different load, and they
  show no cost. The new unit tests take 0.13 s together.
- Not run by a review: the ship tier, the interpreter as a
  separate run, a Worker, a function of a host header. The
  gate runs `a639` on each tier.
- Gate, on the tree of round 3, with no other process:
  `gate full 1515b8832142460b4a1a736cf14eaa7294bf1492 dirty:27 debug 4949/0/10 release 4926/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
  Linux and Windows: not run.
