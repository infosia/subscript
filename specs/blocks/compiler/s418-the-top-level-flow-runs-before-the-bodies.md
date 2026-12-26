<!-- §418 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 418. The top-level flow runs before the bodies

*(Added 2026-12-26.)* Origin: `specs/tracking/backlog.md` item 59
(§379.4 item 1, §380.4 item 1), and the owner decision of 2026-12-26:
the top-level flow is computed before the consumers of the type of a
global. Evidence: `specs/tracking/m59-top-level-flow-before-bodies.md`.

Problem, measured at `a1c1d416` with `tsc` 5.9.2 (`class A { x: i32 =
1; }`, `mk()` returns `A | null`). Each program is the top level of a
module.

| Program | This checker | `tsc` |
|---|---|---|
| `let gt: A \| null = mk(); gt = new A(); const v = gt.x;` | S011 | accepts |
| `… if (gt === null) { gt = new A(); } const v = gt.x + 1;` | S011 | accepts |
| `… gt = new A(); const p = gt; const q = p.x;` | S011 | accepts |
| `class S { static a: A \| null = mk(); } S.a = new A(); const v = S.a.x;` | S011 | accepts |
| `let gt: A \| null = null; const v = gt !== null ? gt.x : 0;` | accepts | TS2339 |
| `function first(): i32 { … for (const v of gen()) … } function* gen() { yield 1; }` | S100 | accepts |

1. **The fifth row breaks design invariant 5.**
2. **The cause is the phase order.** The checker decides the type of
   each global with no annotation in a context with no fact, before
   the top-level flow of §379 and §380 runs. With a type annotation
   each row has the result of `tsc`.
3. **The first four rows are usual setup code**: a default for a
   value that can be null, then a constant from it.
4. **The sixth row has the same cause.** A function body is
   checked in source order, so a call above the declaration of a
   generator with no annotation finds no yield type.
5. **Two earlier prototypes did not close the class** (backlog item
   59): each decided the type two times. The prototype of this form
   decides it one time: the six rows agree with `tsc`, `check`
   gives the same result for 1,263 files, and 5 of 2,144 compiler
   tests fail, each with a cause that the rules below name.

### 418.1 Rules

1. **The top-level flow is a pass of its own, before each body.**
   It runs after the signatures, over the modules in initializer
   order (a dependency before its importer, §137). For each module
   it reads the top-level statements and the variable declarations
   in source order, with one fact set (§379 rule 1, §380 rule 1).
2. **The type of a global with no annotation is decided at its
   declaration in that pass, with the carried facts.** The checker
   reads the initializer one time. This replaces "at the
   declaration, or at an earlier read" of §156 rule 3 for a global.
3. **An earlier demand keeps §156 rule 3.** If an initializer that
   the pass reads needs the type of a global whose declaration the
   pass did not reach, the type is decided there with no fact, and
   the pass does not read that initializer again. A read of the
   value before the declaration is rejected as today (§156, the
   initializer order).
4. **Each body is checked after the pass**: a function, a method, a
   constructor, an instance field, a parameter default, a generic
   template and each instance body, and a descriptor default. A
   body starts with no fact of a global (§380 rule 5). So a body
   reads the final type of each global, wherever the declaration
   is.
   A reader that takes the type of a field as data (the JSON
   checks, `Context.bytesOf`, a Worker message, an async return, a
   layout) decides the member types that its subject type holds
   before it reads them: the first need of §156 rule 3. The time
   of a decision is never the guarantee. A sweep decides each
   member that no reader needs: before the pass, where the bodies
   start, and after each instance queue. A sweep is never inside
   another decision. A global that a field initializer or a
   parameter default reads before the pass is an earlier demand of
   rule 3.
5. **A lambda in an initializer keeps its form of today.** The
   checker reads its body when the pass reaches the declaration,
   in the context of that declaration. A read of a later global in
   the body is an earlier demand of rule 3. Each consumer of the
   lambda in the pass (its defaults, its captures, its effects)
   reads a complete form, as today.
6. **A static initializer keeps its context of today**: no carried
   fact. `tsc` gives the same result (measured: `static v: i32 =
   gt.x` after `gt = new A()` is TS18047 and S011; `static v: i32 =
   gt !== null ? gt.x : 0` after a null declaration is accepted by
   each). Its effects on the carried facts keep §380 rule 4.
7. **The yield type of a generator with no annotation is decided
   before each body of rule 4.** A call above the declaration is
   accepted, also inside a loop that the checker reads more than
   one time. A generator whose yield type needs its own yield type
   keeps the rejection of today. A generator with an annotation is
   a body of rule 4.
8. **A generic call at the top level** puts its instance body in
   the queue of the bodies (rule 4).
9. **Each diagnostic appears one time**, in the order of today:
   by module, then by top-level item (§156).
10. **No lowering changes.** The order of the functions, the
    globals, and the environments in the checked module can change
    where the phase order changes it. No program output changes.
11. **Cost.** The pass reads each top-level item one time, as
    today. The `check` time of the corpus does not grow above the
    noise of the measurement.

### 418.2 Acceptance

1. **Red first.** At the contract pin the accept entry of item 2
   is rejected (S011 at each read, S100 at the generator call), and
   the reject entry of item 3 is accepted.
2. **An accept entry**,
   `corpus/accept/a561-a-global-with-no-annotation-reads-the-top-level-flow.ts`,
   `js-comparable: yes`: the first four rows and the sixth row,
   with output; a function above a global with no annotation that
   it reads. The
   golden is checked by hand against `node`. `tsc` accepts the
   entry.
3. **A reject entry**, `r661`: the fifth row (the diagnostic of
   §378 rule 9; `tsc` TS2339, measured).
4. Unit tests (`compiler/tests/fact_at_the_top_level.rs` and
   `null_fact_at_the_top_level.rs`, or a file beside them) with the
   `tsc` 5.9.2 result of each row as data, each with a control of
   the same shape that gives the other result: the six rows; the
   two static rows of rule 6 (unchanged results); a call between
   the store and the declaration (S011, C17); a forward demand of
   rule 3 (one decision, the result of today); two modules, where
   the importer reads a global with no annotation of the
   dependency that got its type from a fact; an import cycle. The
   round runs `tsc` on each program. If a program is accepted here
   and rejected by `tsc`, the round stops and reports it.
5. A unit test: the decided type of `p` in `gt = new A(); const p =
   gt;` is `A`, read from the checked module.
6. Each diagnostic one time: the tests of
   `compiler/tests/initializer_inference.rs` and
   `local_lambda_self_call.rs` pass with no change of their
   expected diagnostics. The named lambda default of the tracking
   note (`const show = (k: i32, c: Cfg = DEFAULT) …; const banner =
   show(1); const DEFAULT …`) keeps its diagnostic of today.
7. The rejection `GeneratorYieldTypeNotKnown`: its witness is a
   program that rule 7 still rejects. If no program reaches the
   site, the round reports it and removes the site with its table
   rows.
8. Each accept entry and each reject entry of the corpus and each
   example keeps its `check` result, its diagnostic text, and its
   golden, except the entries that state the sixth row as a
   rejection, if one exists; the round names each.
9. The LIR text snapshot moves in the order and the ids of
   functions, globals, and environments only. The round states the
   count of the changed blocks and verifies that no instruction
   text changes other than an id.
10. The `check` time of `examples/` and of the three largest corpus
    files, with the pin and with the change (release CLI, five runs
    each).
11. `tools/gate.sh full` passes. No `.expected` file moves.

### 418.3 Sections this one amends

- §156 rule 3: for a global, the declaration in the top-level flow
  decides the type; an earlier demand keeps the rule.
- §379.4 item 1 and §380.4 item 1 close.

### 418.4 Not in this section

- A copy of a place that has the null fact into a `let` global
  with no annotation: `let gt: A | null = null; let p = gt; p =
  mk();` is accepted, and `tsc` gives TS2322 (the type of `p` is
  `null`). §398 has the rule for a local. Measured at `a1c1d416`;
  older than this section.
- A lambda body that reads a later global whose type comes from a
  fact: `let gt: A | null = mk(); const f = (): i32 => p.x; gt =
  new A(); const p = gt;` is S011, and `tsc` accepts. It is an
  earlier demand of rule 3. A form that checks the body after the
  pass needs the captures of the lambda before its body: the
  callback of `then` reads them in the pass
  (`check/expr/promise_reaction.rs`). Measured at `d800faa9`.
- A field initializer, a parameter default, or the body of a
  generator with no annotation that reads a later global whose
  type comes from a fact: each is an earlier demand of rule 3.
  `class K { q = p; }` above `gt = new A(); const p = gt; const z
  = p.x;` is S011, and `tsc` accepts.
- A chain of 600 generators with no annotation that each call the
  next one stops the checker with a stack overflow. `tsc` also
  fails there. A chain of 100 is accepted. Contrived.
- A fact of a global after a call (C17).
- A forward demand where `tsc` uses a fact of a later statement.
- A field initializer that reads its own class as data: `class C {
  v = 3; s = JSON.stringify(new C()); }` is S100 "initializer type
  depends on its own undecided type", one time. `tsc` accepts,
  because the result type is `string` for every field type. The
  same holds through a second class that holds the first one
  (`class Editor { doc = new Doc(); snapshot =
  JSON.stringify(this.doc); }` with `Doc.owner: Editor | null`).
  Before this section each was S014. An annotation on the field
  makes the program accepted.
  §419 gives the diagnostic its own site, with the annotation.

### 418.5 Open

1. The demand of rule 4 and the walk of a reader are two pieces of
   code. No build check compares them. If a walk reads more than
   its demand, the total check reports "internal error: class …
   field … has no decided type" on the program that reaches it. If
   a demand decides more than its walk, a program gets a cycle
   diagnostic that is not real; only the test rows detect that. A
   form that closes both: the accessor of a field type decides the
   field, and each walk takes a mutable checker. It changes each
   JSON walk and generator. Not started.
2. The cycle diagnostic does not tell the user to add a type
   annotation. Realistic, a message only.
   Closed: §419.
3. A program that S005 already rejects gets one more S100 cycle
   diagnostic if the value of the wrong class is inside a field
   initializer with no annotation of one of the two classes:
   `class Player { hp = 10; threat = weigh(new Enemy()) + 1; name
   = "p"; }` with `class Enemy { hp = 5; threat = 3; }`. The
   structural comparison for the relation to `tsc` decides the
   field that is in progress. Contrived.
   Closed: §419 rule 4.
4. The check time doubles for each level of a chain of generators
   with no annotation that a retried loop calls: 13 levels take
   0.28 s. Contrived.
5. Two classes that construct each other in field initializers,
   read by `JSON.stringify` at the top level, stop the checker
   with a stack overflow. The same program in `main` stops the
   checker before this section. Contrived.
6. `compiler/src/check/expr/operator.rs` has 1,983 lines,
   `check/mod.rs` 1,974, and `check/expr/call.rs` 1,971. The limit
   is 2,000 (§5.y).
   Closed: the split after this section brings each file to
   1,500 lines or less.

### 418.6 Phase Review

Seven rounds of the coding agent and six passes of a reviewer with
no context. Each pass read the cumulative diff, or the diff of the
last round, and ran probes against the checker of `a1c1d416` and
`tsc`.

| Pass | Finding | Fix |
|---|---|---|
| 1 | MAJOR 2: `JSON.stringify` of a class with a field with no annotation is S014 in the pass; a generator called above its declaration in a retried loop is S100. MINOR 6. | Field types before the pass; the generator state in the loop transaction. |
| 2 | MAJOR 1: the same S014 for a generic instance that the pass creates. MINOR 2. | Member types at the creation of an instance (taken out again after pass 3). |
| 3 | MAJOR 3: a cycle that is not real for a generic class whose member reads its own global; the internal error reached two ways. MINOR 2. | Rule 4 as it stands: a reader demands; the time of a decision is no guarantee. |
| 4 | MAJOR 2: the demand decides more than the walk reads (descriptor literal, parameter defaults). MINOR 3. | The demand follows the forms of the walk; a reader of direct fields decides those fields only. |
| 5 | CRITICAL 1: a read of a later field of an ordinary class reports the internal error (`embedded_header_projection` reads the first field before it tests the class kind). MINOR 4. | The test before the read; the same at two more readers. |
| 6 | MINOR 1 (item 3 of §418.5). | Recorded. |

No CRITICAL or MAJOR is open. The MINOR findings that are not
fixed are §418.5 items 2 to 5 and the last item of §418.4.

Measured on the last tree:

- `tools/gate.sh full`: `debug 4661/0/10 release 4638/0/10 skips
  2/0 clippy 5/10/12 goldens-moved 1 exit 0`. The moved golden is
  the LIR block of `a561`. The gate passed after rounds 2, 3, and
  4 also, and detected none of the findings of passes 1 to 3.
- `check` of the 1,399 files of `corpus/` and `examples/` against
  the checker of `a1c1d416`: the results differ for `a561` and
  `r661` only.
- 261 accepted corpus entries with each top-level class moved to
  the end of the file: no result differs from the checker of
  `a1c1d416`, and no internal error.
- `tools/hygiene.sh`: exit 0.

Pass 6 read the changes of round 7 only. No pass read the whole
diff after round 3.

