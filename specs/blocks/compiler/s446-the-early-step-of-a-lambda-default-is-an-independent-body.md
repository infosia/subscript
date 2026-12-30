<!-- §446 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 446. The early step of a lambda default is an independent body

*(Added 2026-12-30.)* Origin: backlog item 103; §443.5
items 2, 5, and 6.

Problem, measured at `62a85bc3`. §443 checks the defaults of a
lambda early in two places: at a read of a group member before
its declaration, and for a lambda whose body is deferred. The
early step runs in the expression state of the reader.

| Program | Before §443 | Now |
|---|---|---|
| `const A = async (): Promise<i32[]> => [await M(1), await M(2)];` `const M = async (x: i32, d = [go(1), go(2)]): Promise<i32> => d.length + x;` | `3 4` | S013 at the handles of the default |
| module level: `const T = [async (x: i32, y = [go(2), go(3)]): Promise<i32> => x];` | runs | S013, two times |
| `const A = (): string => JSON.stringify(M(1));` `const M = (x: i32, o = n as object): i32 => x;` | S011 "`object` is a boundary-only type" | runs |

The reader is inside an array literal in rows 1 and 2, and
inside a JSON argument in row 3. The depth of the array
literal and the mark of the JSON argument are state of the
checker, and the default takes them from the reader.

### 446.1 Rules

1. **The early step checks the defaults as an independent
   body**: the expression state of the reader does not reach
   a default. The state is the state that
   `enter_independent_body` sets aside, and the depth of an
   array literal. The verdict and each diagnostic of a
   default are those of the same lambda with no earlier
   reader and with its body checked at its declaration.
2. **One function enters and one function leaves that
   state** for the two early paths and for the defaults step
   of a body that is checked at its declaration. A field of
   the expression state that a later section adds is set
   aside in that one place.
3. **No other program changes, apart from these two kinds.**
   Each new verdict is the verdict of the same body where a
   plain statement reaches it first.
   - The depth of an array literal is set aside for each
     independent body, not only for a default of a lambda. A
     generic class whose constructor default holds an array
     of handles, with its first instance inside an array
     literal, had a false S013 and now runs.
   - A lambda that stands in a JSON argument or in a `for…of`
     subject, with a default that holds `as object`, ran and
     is now S011, as the same lambda in a plain statement is.

   *(Changed 2026-12-30 after the review, which measured the
   two kinds.)*

### 446.2 Acceptance

- The three rows have the result of the column "Before §443".
- A test: for each field of the expression state that a
  reader can set in source (an array literal, a JSON
  argument, a `for…of` subject, a container context, and
  each other field that the report can reach from source), a
  member with a default whose verdict depends on that field,
  alone and with a reader that sets the field. The two
  verdicts are equal, and equal to a value written by hand.
  The test has a firing control: the same default in the
  reader's own expression has the other verdict.
- The items of §443.5 item 5: the test
  `resumed_undefined_parameter_has_one_diagnostic` tests a
  fact or is removed; the header of
  `codegen/tests/lambda_default_scope.rs` states the cost
  that the file has; no comment states a former behaviour.
- The items of §443.5 item 6 that are in `check/expr/lambda.rs`
  and `check/initializer.rs`: no clone of a frame that the
  code can move, one take of `fx.narrowed`, one insert of a
  parameter name.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference.

### 446.3 The form in the code

`enter_independent_body` and `leave_independent_body`
(`check/top_level_flow.rs`) set aside and restore 16 flags and
the depth of an array literal. The defaults step uses the pair
in `decide_lambda_parameters` (the two early paths) and in
`check_lambda_body`. The other callers of the pair are the
on-demand decision of an initializer, a generator body, a
pending function body, a generic instance, a constraint
check, and a class instance.

### 446.4 Open

1. The body of a lambda in a JSON argument or in a `for…of`
   subject accepts `n as object`; the same body in a plain
   statement is S011. At the pin too. Contrived.
2. No test holds the generic class row of rule 3.
3. `compiler/tests/lambda_default_expression_state.rs` has
   rows for three fields: the depth of an array literal, the
   JSON argument, and the `for…of` subject. By reading, no
   source reaches the 14 other fields around a call of a
   later group member; the file does not say so. The JSON and
   `for…of` rows test the read before the declaration only.
4. `forward_read_pin_results`
   (`codegen/tests/lambda_default_scope.rs`) has a comment
   that calls its expected values results of the pin.
5. Not run by a review: a Worker lambda, a `TaskGroup` local
   in a default, the interpreter, hot reload.

### 446.5 Phase Review

One job of the coding agent and one review.

- Round 1. 25,346 earlier review programs on the pin and on
  the new build: 18 differ, each with a reader in an array
  literal, a JSON argument, or a `for…of` subject. Ten lose a
  false S013 and run, three lose a second S013, three get
  back an S011. `corpus/` and `examples/`: no difference.
- Review: CRITICAL 0, MAJOR 0, MINOR 4 (items 1 to 4 above;
  the first two changed rule 3). About 2,790 programs. 912
  programs over each caller of the pair, with a reader
  outside an array and at depth 1 and 2: the codes and the
  count of the diagnostics of one declaration are equal for
  each reader, and no S013 is lost. 1,720 programs over the
  two early paths: the verdict with a reader equals the
  verdict of the member alone. The removed insert and the
  removed clone were duplicates (72 and 64 programs equal on
  the two builds).
- §443.5 items 2, 5, and 6 are closed by this section, apart
  from the shared captures of a frame.

Gate: `gate full 56c2482b3f3d33b9d2a4c8735142c4f9df838b83 dirty:5 debug 4896/0/10 release 4873/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`. The Linux and Windows gates did not run.

### 446.6 Not in this section

- Backlog items 96, 97, 105, 107.
