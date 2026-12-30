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
3. **No other program changes.**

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

### 446.3 Not in this section

- Backlog items 96, 97, 105, 107.
