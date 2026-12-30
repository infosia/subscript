<!-- §443 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 443. A lambda default with no annotation reads an earlier local

*(Added 2026-12-30.)* Origin: backlog item 95; §440.5 item 2.

Problem, measured at `f7041a2a`. Each program is the body of a
function. `tsc` accepts each row, and `node` runs it.

| Program | Here |
|---|---|
| `const M = (x: string): string => x;` `const L = (a: string, b = M(a)): string => a + b;` | S100 "`M` is read before its declaration in this block" |
| the same with `b: string = M(a)` | runs |
| the same with `M` a function, a `let`, or a method | runs |
| `const k = "q";` `const f = (): string => { const L = (a: string, b = k): string => a + b; return L("p"); };` | the build stops: `unknown local k` |
| the same with `b: string = k` | runs |
| `const M = …;` `const f = (): string => { const L = (a: string, b = M(a)): string => a + b; return L("p"); };` | the build stops: `unknown local M` |

`M` is declared before `L` in each row, so the S100 text is
false. The second group is a stop of the build for a default
that reads one outer `const`.

### 443.1 Rules

1. **An annotation of a parameter does not change what its
   default can read.** A default with no annotation checks in
   the scope and at the point where the same default with an
   annotation checks. The parameter has the type of the
   default, as it has now.
2. **A default with no annotation that calls a lambda declared
   before its own lambda is accepted** where the form with
   the annotation is accepted, and gives the same value.
3. **A default with no annotation, in a lambda inside another
   lambda, that reads a local of an outer function is
   accepted** where the form with the annotation is accepted.
   The build does not stop.
4. **Each present rejection of the annotated form stays for
   the form with no annotation**: a default that reads a
   lambda declared after its own lambda is S100 in both forms
   (`tsc` accepts; backlog), and a member of a group that
   needs a result type (§293) keeps its diagnostic.
1a. **Rule 1 holds for each fact of the check, not only for
   the verdict.** A local that the default reads, also in a
   call argument, is the local that the annotated form reads:
   `const k = "out"; const L = (a: string, b = wrap(k)): string => a + b;`
   called where another `k` is in scope reads the first `k`
   (the pin read the second one, in both tiers; `node` and the
   annotated form read the first). A write of an outer `let`
   has the diagnostic of the annotated form and no other
   (`let k = "q"; k = "r"; const L = (a: string, b = k) …` was
   S009 at the pin; the annotated form runs).
1b. **The form with no annotation has the verdict of the
   annotated form also where the pin accepted more.** The pin
   decided the type with each outer narrowing fact, also a
   fact that the body of a lambda does not keep
   (`if (c.o !== null) { const C = (x: string, y = c.o): string => x + y; c.o = null; C("a"); }`
   trapped at run time). The default now has the type that
   the entry state of the body gives.
5. **No other program changes**, apart from rules 1a and 1b.
6. **A read of a group member before its declaration keeps
   its result.** `const A = (): i32 => B(1);`
   `const B = (x: i32, y = 2): i32 => x + y;` runs, and a wrong
   argument of that call keeps its S100. No diagnostic prints
   an undecided type.
7. **A member is decided one time, and the group has one
   record.** `check` of a group costs the order of the pin for
   each form that the pin accepts.

8. **A default that names its own parameter or a later
   parameter of its lambda is S100**, in both forms
   (`(a: string, b = b) => …`; `tsc`: TS2372, TS2373). It does
   not read an outer local of that name. At the pin the
   annotated form stopped the build.
9. **A parameter whose default is rejected gives no second
   diagnostic in the body**, and no diagnostic prints an
   error type. This holds for each compound assignment with an
   operand of the error type, also outside a lambda.

### 443.1a The form

*(Added 2026-12-30 after the review of the first round, which
found rule 1a open and a regression of rule 6.)* The type of
a default with no annotation was decided in a copy of the
outer frame. The copy had no lambda identity and the start
position of the outer frame, and its results were lost or
copied back. Captures, write positions, and the state of the
group each differed from the annotated form at a different
site.

- **The frame record of a lambda is made one time.** It holds
  the identity of the lambda, its start position, its
  captures, the scope of its parameters, the decided
  parameter types, and the checked defaults.
- **The check of the parameter defaults is the first step of
  the check of the body.** One function puts the context in
  the entry state of the body: the frame record, the scope
  of the parameters, the narrowing facts that hold in a
  lambda, and each other flow fact. The defaults are then
  checked in order, an annotated default against its type
  and a default with no annotation for its type. One
  function restores the outer flow state at the end. The two
  forms are one path.
- **Where a type is needed before the body is checked** (a
  deferred body, a read of a group member before its
  declaration), the entry, the defaults step, and the exit
  run early. The body check later continues from the record
  and checks no default again. A default is checked one
  time: one set of lambda identities, of class instances,
  and of diagnostics.
- **Where the body follows the defaults step, the lambda is
  entered one time.** The early step is for a read before
  the declaration and for a deferred body only.
- **The early step ends with a suspend, and the body starts
  with a resume.** The suspend moves the state of the lambda
  at the end of the defaults step into the record: the
  frame, the scope of the parameters, the narrowing facts
  inside the lambda, and the facts that the parameter
  declarations hid. The resume installs that state and does
  not compute the entry state again. *(Added 2026-12-30
  after the fourth review: a second entry kept an outer null
  fact for a parameter of the same name, and an accepted
  program read `null`.)*
- **A structure that the check of a lambda writes for the
  outer function is not replaced by a copy**: the origins of
  the async handles and of the task groups, and the captures
  of the enclosing frames. The stored flow state of a group
  holds only state that no lambda check writes outward.
- **No decision runs on a copy of the context, and no
  decision restores the state of the checker.** *(Changed
  2026-12-30 after the third review. A decision that checked
  the default, discarded the check, and checked again left a
  type that named a deleted class instance, and gave a
  lambda the identity of a discarded one: an accepted
  program printed a wrong value.)*
- **A group is one record, a value of the scope of its
  block.** A rollback of the context restores it. It keeps
  the flow state of the first declaration of its run. A read
  of a member before its declaration sets aside the frames,
  the scopes, and the flow state of the reader, runs the
  early step with the flow state of the group, and puts them
  back. The facts of the reader are not used.

### 443.2 Acceptance

- Accept entries, Red at the pin: one with the forms of
  rule 2 (S100 at the pin), one with the forms of rule 3 (the
  build stops at the pin). Three tiers give the golden;
  `node` agrees.
- A test compares two verdicts that are derived separately:
  for each default expression of a list and each position of
  the lambda (a function body, a method, a lambda in a
  lambda, a lambda in a lambda in a method, the module top
  level, a block in a loop), the program with
  `b: T = e` and the program with `b = e` have the same
  verdict and, where they run, the same output. The list
  holds a call of an earlier `const` lambda (with and with no
  result annotation), an outer `const`, an outer `let`, an
  outer parameter, a call of a function, a method call on an
  outer local, a member of the same group, a later lambda,
  and the lambda itself where the checker ends (§440.5
  item 3 is not in this section; leave that form out and say
  so). The test states its cost.
- The same test compares the output of each cell that runs
  with a value written by hand, for the rows where a caller
  holds a local with the name that the default reads: two
  forms that agree can both be wrong. A stop of the build is
  never an agreement.
- A table of reads before the declaration (fewer arguments,
  all arguments, a wrong argument, as a value, mutual
  recursion, three members), each with the result of the pin.
- `check` of 200 `const` lambdas in one function costs the
  order of the pin (0.081 s there).
- `check` of `corpus/` and `examples/` and `run` of the accept
  and trap entries: no difference from the pin apart from the
  new entries.

### 443.3 Not in this section

- A default that reads a lambda declared after its own lambda.
- A lambda whose default calls the lambda itself (backlog
  item 96), and a group of local lambdas where a default
  calls a member of the group (item 97). If the cause of this
  section closes one of them, the report states it.

### 443.4 The form in the code

- `check/expr/lambda.rs`: `enter_lambda` and `exit_lambda` are
  the one entry and the one exit. The `LambdaFrame` record
  holds the frame with its captures, the scope of the
  parameters, the decided types, the checked defaults, the
  ten fields of the inner flow state (`LambdaFlow`), the
  facts that the parameter declarations hid, and the tails of
  the async origins and of the task group origins that the
  defaults made.
- `check/lambda_group.rs`: a group is one record in the scope
  of its block. A read of a member before its declaration
  sets the reader aside and runs the early step.
- `check/initializer.rs`: `decide_lambda_parameters` is the
  early step of a deferred body. The deferred arguments of a
  root call save the context after the entry.
- `check/transaction.rs`, `check/loop_flow.rs`: a second
  check of a loop body restores the two `staying` sets with
  the lambda identities.
- `codegen/src/lir/call.rs`: a call of a group member takes
  its defaults from the parameters of the callee.
- A default that names its own or a later parameter has the
  rejection site `LambdaDefaultParameterBeforeDeclaration`.

### 443.5 Open

1. A reader lambda that holds a local with the name of an
   outer local that the default of a later member captures,
   and that calls the member before its declaration, stops
   the build with "duplicate local". The annotated form
   stops at the pin; the form with no annotation ran there
   and read the local of the reader. A call after the
   declaration runs. Rare. 20 review files. Closed by §445.
2. The early step does not isolate the expression state of
   the reader: the depth of an array literal, and the marks
   of a JSON argument and of a `for…of` subject. A member
   with a default `d = [go(1), go(2)]` (handles) that a
   reader calls before its declaration inside an array
   literal has a false S013; the pin ran it. A default
   `o = n as object` of a member that a reader calls inside
   `JSON.stringify(…)` loses its S011. No wrong value was
   found. Contrived. The fix is mechanical: the early step
   enters an independent body. Backlog item 103.
3. A default that reads a lambda declared after its own
   lambda is S100 in both forms; `tsc` accepts. Rule 1b
   rejects `if (c.o !== null) { const C = (x: string, y = c.o) … }`
   in both forms; the pin ran the form with no annotation,
   and `tsc` accepts.
4. `b = []`, an object literal, and a lambda with a block
   body cannot be a default with no annotation.
5. Tests: `resumed_undefined_parameter_has_one_diagnostic`
   cannot fail (its parameter type is S012 itself). The
   header of `codegen/tests/lambda_default_scope.rs` states
   the cost of 13 tests and the file has 25; two comment
   lines state a former behaviour. No program shows that the
   restore of the `staying` sets is needed, and none shows
   that it is not.
6. By reading: `initializer.rs` clones a frame that it can
   move; `enter_lambda` clones and then takes `fx.narrowed`;
   one `parameter_names.insert` is double. The captures of a
   frame are shared, so a loop attempt that the checker rolls
   back can leave a capture in an enclosing frame; no program
   is known.
7. `a630` runs at the pin. It guards rule 6 and is not Red.
8. Not run by a review: a Worker lambda, `using` in a lambda,
   the interpreter outside the corpus, hot reload.

### 443.6 Phase Review

Eight jobs of the coding agent and five reviews. Each of the
first four reviews found a CRITICAL defect, and each was a
property of the form.

- Round 1 changed two sites. Review 1: CRITICAL 1, MAJOR 4.
  A default argument read a variable of the caller with the
  same name (at the pin too); a call of a member before its
  declaration, which ran at the pin, failed. Cause: the
  decision ran in a frame that was not the frame of the
  lambda. Rules 1a, 6, 7.
- Round 2 added tests only and reported the missing fact: no
  lasting identity, start position, captures, or parameter
  scope of a lambda. Round 3 made the `LambdaFrame` record
  and decided on the live context. Review 2: CRITICAL 2,
  MAJOR 4. A second check of a loop body gave a member the
  default of another member (`b 21, c 21`); a default that
  read a narrowed `let` kept the fact after a write. Cause:
  the decision left state behind.
- Round 4 decided on a copy, restored the checker from a
  list, and checked each default two times. Review 3:
  CRITICAL 2, MAJOR 1. A decided type named a class instance
  that the restore deleted; a lambda took the identity of a
  discarded one and lost an S009. `check` of 800 lambdas
  with statements between them cost 1.329 s (the pin:
  0.099 s). Cause: a restore by a list is not total.
- Round 5 added tests. Rounds 6 and 7 built the form of
  §443.1a with no copy and no restore, and rules 8 and 9.
  Review 4: CRITICAL 1, MAJOR 1. The body entered the lambda
  a second time and computed the entry state again: a
  nullable parameter took the fact of a narrowed outer local
  with the same name, and an accepted program read `null`
  (the pin: S011). An outer handle that the body awaits had a
  false S013. Each member with such a default took that
  path.
- Round 8: one entry where the body follows; a suspend and a
  resume where it does not. 10,907 review files against the
  pin: 295 that the pin rejected run, and `tsc` accepts each;
  35 that ran print another value, and each read a variable
  of the caller at the pin; 7 are S100 by rule 8, and `tsc`
  rejects each; 5 are S100 by rule 1b; 20 stop (item 1 of
  §443.5, 12 ran at the pin). `corpus/` and `examples/`: only
  `a628` and `a629` differ.
- Review 5 (the tree of round 8): CRITICAL 0, MAJOR 0,
  MINOR 4 (items 2, 5, 6 of §443.5). About 5,500 programs.
  320 members, alone and with an earlier reader: the
  diagnostics and the output inside the member are equal.
  480 reader forms agree with `node`. 878 pairs with a
  deferred body differ in item 2 only. 3,132 files against
  round 7: each of the 49 changes is a fix of a finding.
  Three rows of the new test fail on the build of round 7.
  The 160 sources that the pin rejected: 156 agree with
  `node`, 4 are item 1. Cost against the pin: 1.02 and 1.03
  for 200 and 800 lambdas with statements between them, 0.73
  for 400 members of one run, 0.39 s for 300 readers of 300
  members (the pin: more than 20 s).
- The full gate had exit 0 on the trees of rounds 1, 3, and
  7, each with a CRITICAL defect: the corpus and the tests
  had no program of those shapes.
  `codegen/tests/lambda_default_scope.rs` holds them now.
- Defects that the reviews found at the pin, outside this
  section: backlog items 104 to 107.

Gate: `gate full 65201694e5df8315d32f7679064fd69494952f52 dirty:33 debug 4873/0/10 release 4850/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`. The Linux and Windows gates did not run.
