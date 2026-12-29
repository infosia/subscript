<!-- §438 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 438. A lambda parameter default is an initializer

*(Added 2026-12-29.)* Origin: backlog item 81; §430.6. Owner
decision, 2026-12-29: reject the form; do not place the
temporary for each kind of lambda.

Problem, measured at `a2f8827e`. `gns(): string | null` is a
function; `g` is a lambda that the enclosing function holds.
`tsc` accepts each row.

| Default of the parameter `v` | Function, method, constructor | Lambda in a module `const` | Lambda in a function |
|---|---|---|---|
| `gns() ?? "d"` | S100 | the build stops: `unknown local` | runs |
| `gk()?.s?.length ?? 3` | S100 | the build stops | runs |
| `g() ?? "d"`, `g` captured | not applicable | not applicable | the build stops |
| `(gb().b \|\|= true)` | S100 | the build stops | runs |
| `N ?? "d"`, `N` a place | runs | runs | runs |
| `dflt()`, a function that holds the `??` | runs | runs | runs |

The checker stores a receiver that is not a place in a
temporary, and it puts the temporary before the statement that
owns the expression. A parameter default has no statement
before it. A function default rejects the temporary (§82.1
rule 3). A lambda default does not, and the temporary goes to
the statement that holds the lambda. That statement runs one
time; the default runs at each call.

### 438.1 Rules

*(Rules 1 and 2 withdrawn 2026-12-29 by §439: a default that
needs a stored receiver runs, in a lambda and in a function.)*

1. **A lambda parameter default is an initializer.** A default
   of a lambda parameter that needs a stored receiver has the
   S100 of a function parameter default, with the same text.
   The rule is the same for a lambda in a module `const`, in a
   function, in a class field, in an argument, and for an
   `async` lambda.
2. **The diagnostic shows the alternative.** The `= subscript:`
   block shows a function that holds the expression, and the
   default that calls it.
3. A default that needs no stored receiver does not change.

### 438.2 Not in this section

- A stored receiver in a function parameter default, in a
  field initializer, and in a module `const` initializer is
  S100 today, and `tsc` accepts each (backlog item 91).

### 438.3 Acceptance

1. Reject entries, each header with the measured `tsc` result:
   the module `const` lambda with `??`, with `?.`, and with
   `||=` (each stops the build at the pin); the `async` lambda;
   the lambda in a function with a captured callee (stops the
   build at the pin); the lambda in a function with `gns()`
   (runs at the pin).
2. An accept control in an existing or a new entry: a lambda
   default with a place receiver, and a lambda default that
   calls a function that holds the `??`; in a module `const`
   and in a function.
3. A unit test with a firing control of the same shape: for
   each kind of stored receiver that the function default
   rejects, the lambda default has the same code and text.
4. No program of `corpus/` and `examples/` changes its verdict
   or its output, apart from the new entries; the emitted C of
   each accept entry is byte-equal.
5. `tools/gate.sh full`: exit 0.

### 438.4 The form

- `check_parameter_default` (`check/initializer.rs`) enters the
  initializer owner itself. A function, a method, a
  constructor, and a lambda call it; no caller sets the owner.
- The kinds of stored operand: a receiver of `??`, `?.`,
  `||=`, `&&=`, and `??=`; the receiver of a `push` with two
  arguments or more; an argument of such a `push`. A `push`
  with one argument, and `gk().n += 1`, store nothing and
  run in each kind of default.
- The two diagnostic entries (`divergence/established_tail.rs`)
  show a field initializer and a parameter default in each
  block. They serve the field, the module `const`, and the
  parameter default.

### 438.5 Open

*(§439 closed the three items: the defaults run, and the
diagnostic and `SyntheticUse` are deleted.)*

1. Defaults that an ordinary program writes are S100 in a
   lambda, as in a function: `m.get("a") ?? "d"`,
   `arr[0] ?? "o"`, `k?.q() ?? null` (backlog item 91).
2. The unit test states the kinds of stored operand by hand;
   a new variant of `SyntheticUse` does not make it fail.
3. The example of the diagnostic shows `??` for `||=`, `&&=`,
   and `??=` too. At the pin too.

### 438.6 Phase Review

Two rounds of the coding agent and one review, of round 1:
CRITICAL 0, MAJOR 0, MINOR 4.

- 97 programs of lambda defaults that need no stored receiver
  (an earlier parameter, a captured local, `this`, a nested
  lambda with `??` in its body, callbacks, async, generic
  forms): each has the verdict and the output of the pin, and
  the output of `node`.
- 21 default expressions in 35 positions, 735 programs: no
  internal error in the new build; one initializer S100 for
  each site.
- `check`, `run`, and the emitted C of 576 files of
  `corpus/accept` and `examples/` equal the pin; of the 627
  reject files, `r708` to `r713` differ.
- MINOR 1: the two blocks of the diagnostic showed two
  programs. MINOR 2: the six new rows changed the example of
  the S100 rule in the generated reference. MINOR 3: no test
  row for a lambda in an argument. Round 2 closed the three;
  §438.5 item 2 is the other part of MINOR 3. MINOR 4: the
  backlog item, deleted in this commit.

No review read round 2: it changed two diagnostic entries, the
order of six rows, six entry files, and one test.

The coding agent ran the gate on the tree of round 1 with no
request; the gate below is the planner's, on the tree of
round 2.

Gate: `gate full c491c4d7… dirty:15 debug 4818/0/10 release 4795/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`. The Linux and Windows gates did not run.

`r708` to `r712` stop the build at the pin; `r713` runs at the
pin. The unit test costs 0.10 s (66 checker calls).
