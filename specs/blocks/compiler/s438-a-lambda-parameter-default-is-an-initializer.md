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
