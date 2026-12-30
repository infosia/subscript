<!-- §445 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 445. A capture and a declaration of a lambda can have one name

*(Added 2026-12-30.)* Origin: backlog items 104 and 106;
§443.5 item 1.

Problem, measured at `7963640a`. Each program is the body of
`main`. `tsc` accepts each row.

| Program | Here | `node` |
|---|---|---|
| `const n = 3; const show = (): i32 => twice(n); const twice = (n: i32): i32 => n * 2;` `show()` | the build stops: "duplicate local `n` in one scope" | `6` |
| the same with `twice` declared first | `6` | `6` |
| the same with `twice = (x: i32): i32 => { const n = x * 2; return n; }` | the build stops | `6` |
| `const k = 7; const L = (x: i32, y: i32 = k): i32 => { const k = 50; return x + y + k; };` `L(1)` | the build stops | `58` |
| the same as a function or a method with a global `k` | `58` | `58` |
| `const k = 7; const A = (): i32 => { const k = 1000; return L(1) + k; }; const L = (x: i32): i32 => x + k;` `A()` | the build stops | `1008` |
| three members, each with a parameter that has the name of a capture of another | the build stops | `19` |
| the first row with async members; with `twice` as a value (`[1, 2].map(twice)`) | the build stops | `6`; `5` |

The checker accepts each program. The members of a lambda
group share one environment (§293 rule 4), so each member
holds each capture of the group. The code of a lambda
declares its captures, its parameters, and the declarations
of its body in one scope of the LIR. A capture and a
parameter, or a capture and a body declaration, with one name
are two declarations in that scope. A lambda that is in no
group has the same stop if its default reads a capture and
its body declares that name.

### 445.1 Rules

1. **In the code of a lambda, the captures are in a scope
   outside the scope of the parameters, and the declarations
   of the body are in a scope inside the scope of the
   parameters.** A parameter hides a capture with its name. A
   body declaration hides a capture with its name. This is
   the scope order of the source: a default reads the
   capture, and the body reads its own declaration.
2. **The check does not change.** A parameter and a body
   declaration with one name stay S017 (`tsc`: TS2300). A
   read of a body declaration before it stays S100 (`tsc`:
   TS2448).
3. **A member reads the value of its own name.** In each row
   of the table the output is the output of `node`: a
   member that has a parameter or a declaration `n` reads
   that `n`, and a member that reads the outer `n` gets the
   capture.
4. **The same holds for each kind of lambda code**: a member
   of a group, a lambda in no group, an async lambda, a
   generator lambda if one can hold a capture, a default
   function of a lambda (§440), and a group value.
5. **No other program changes.** The emitted C of each
   accept entry that has no such name is the C of the pin,
   apart from a difference that the report lists and
   explains.

### 445.2 Acceptance

- An accept entry, Red at the pin (the build stops there),
  with each row of the table that stops. Three tiers give the
  golden. It is `js-comparable`. The golden holds the values
  of `node`; the corpus gate compares it in each tier, so no
  second test runs the entry.
- A test builds the LIR forms that stay wrong for a function
  of the lambda kind: two parameters of one name, two body
  declarations of one name, and one capture two times still
  fail in the builder.
- `check` and `run` of `corpus/` and `examples/` against the
  pin: no difference apart from the new entry. The count of
  accept entries whose emitted C differs, with the reason.
- The LIR text golden moves only if the form of rule 1
  changes the text; the report says which.

### 445.3 The form in the code

`FunctionBuilder::new` (`codegen/src/lir/builder.rs`) gives a
function of the lambda kind three name scopes: the captures
and the environment, the explicit parameters, and the body. A
group member, a lambda in no group, the state function of an
async lambda, a default function of a lambda, and a group
value use this one constructor. The interpreter runs the same
LIR. No lowering makes a generator lambda with a capture. The
release at an exit finds an explicit parameter of a lambda in
the second scope.

### 445.4 Open

1. A parameter that hides a capture, and that a lambda in the
   body writes, gets one more frame slot than the same
   program with another name: the address analysis
   (`codegen/src/lir/address_taken.rs`) names a declaration
   by name and position, and a capture and a parameter of a
   lambda both have the position of the lambda. The value is
   right. 38 of 538 pairs of emitted C.
2. `let c = 0; const inc = (): void => { c++; }; const use = (c: i32): i32 => { inc(); return c; };`
   is S009 at the pin and now; `tsc` accepts. Backlog
   item 109.
3. Not run by a review: the tree of round 2 (tests only); hot
   reload of a group with a hidden name; the interpreter
   outside the corpus.

### 445.5 Phase Review

Two jobs of the coding agent and one review.

- Round 1 changed the builder. `a632` stops the build at the
  pin. The emitted C of the 619 older accept entries is equal
  to the pin. 98 earlier review programs with this stop run.
- Review (the tree of round 1): CRITICAL 0, MAJOR 0, MINOR 3.
  1,144 generated programs (8 types, 19 kinds of a hidden
  name, 8 shapes): the 954 that are accepted equal `node` in
  the dev and ship tiers, and the 324 that the pin runs equal
  the pin. About 180 more programs: one difference from
  `node`, which is the copy of a value class. Peak memory of
  10 programs at 200,000 iterations agrees within 0.2 MB with
  the same program with another name. A parameter and a body
  declaration of one name stay S017 in 22 programs.
- Round 2 (tests only): the unit test builds the lambda kind,
  and the test that ran `a632` a second time is removed. The
  first acceptance text asked for that test; the corpus gate
  does the same work.
- §443.5 item 1 is closed by this section.

Gate: `gate full 024b97a377cfc1799addec795ed9c052ad393a53 dirty:6 debug 4893/0/10 release 4870/0/10 skips 2/0 clippy 5/10/12 goldens-moved 1 exit 0`. The moved golden is the LIR text golden, which gains `a632`. The Linux and Windows gates did not run.

### 445.6 Not in this section

- A declaration identity for each local of the checked
  program.
- Backlog items 96, 97, 105.
