<!-- §435 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 435. A pattern argument takes a string-literal alias

*(Added 2026-12-29.)* Origin: backlog item 83; a review of §431.

Problem, measured at `4baac696` in the dev tier, with
`type A = "x" | "y";`, `a: A` with the value `"x"`, for a plain
and a wire-mapped alias. `tsc` accepts each program, and the
checker reports no error.

| Program | subscript | `node` |
|---|---|---|
| `"xay".replace(a, a)` | the build stops: "internal lowering error", a verifier error | `xay` |
| `"xaxy".replaceAll(a, "-")` | the build stops | `-a-y` |
| `"xay".split(a)` and `split(a, 1)` | the build stops | `\|ay` |
| `"xay".replace("x", a)` | `xay` | `xay` |

The three positions take a `string` or a `RegExp`. The checker
selects between the two by a test of the argument type, and an
alias passes the test with no conversion to a `string`, so the
lowering gets a discriminant where it expects a string. 53
other forms that use an alias as a string run with the output
of `node`: each other parameter of a string method, a user
function, an array, `Map`, and `Set` method, a template, `+`,
`===`, a `RegExp` constructor and `test`, JSON, and an alias as
the receiver of a string method.

### 435.1 Rules

1. **A pattern argument of a string-literal alias is a
   string.** In `replace`, `replaceAll`, and `split`, an
   argument whose type is an alias, plain or wire-mapped, has
   the conversion to `string` that a `string` parameter gives,
   and the call has the result of the same call with the member
   text.
2. **One conversion for an argument.** An argument position of
   a built-in method that accepts more than one type decides
   the type, then gives the argument the conversion to that
   type by the function that a single-type parameter uses. No
   position passes an argument with the type of its expression.

### 435.2 Not in this section

- An alias in `for…of`, in a spread, as an indexed value, and
  in a relational operator (`a < "y"`): S014 or S100 today;
  `tsc` accepts each (backlog item 87).

### 435.3 Acceptance

1. An accept entry, `js-comparable`, in the three tiers, Red at
   the pin (the build stops): `replace`, `replaceAll`, `split`
   with and with no limit, each with an alias pattern, for a
   plain and a wire-mapped alias; a narrowed `A | null`; an
   alias as the pattern and as the replacement in one call; an
   alias as the receiver and the pattern.
2. A parity test with its axes derived: for each string method
   in the method table of the checker, and each parameter that
   accepts a `string`, one program with a `string` argument and
   one with an alias argument of the same text: the verdict and
   the code are equal, and where the two run, the outputs are
   equal. The test holds the three methods that reject a string
   pattern (`match`, `matchAll`, `search`): the verdict and the
   code are equal for the three argument kinds. The method
   table has no row for them, so the test cannot derive that
   set. The cost is stated and measured.
3. `check` and `run` of each `.ts` of `corpus/` and `examples/`
   equal the pin; the emitted C of each accept entry is
   byte-equal.
4. `tools/gate.sh full`: exit 0.

### 435.4 The form

`check_string_pattern_method`
(`compiler/src/check/expr/namespace.rs`) applied the conversion
to a copy of the pattern argument, so the argument kept the
type of its expression. It applies `require_expr_assignable` to
the argument, for the `string` side and for the `RegExp` side.
The same function converts the replacement.

The other argument positions that select a type by a test of
the argument (`Array.from`, a `Set` source, `JSON.stringify`,
`new Date`, `Context.free`, the byte functions of `Context`, a
collection callback) have no such copy: the coding agent read
them, and the review ran 1,080 programs on them.

`codegen/tests/string_pattern_alias.rs` derives its positions
from `StrFn::ALL` and `params()`: 25 methods, 13 positions that
take a `string`. It runs a `string`, a plain alias, and a
wire-mapped alias in one module each in the interpreter. It is
Red with the copy form ("expected runtime handle, found I(0)").
Cost: 0.014 to 0.045 s in a debug build.

### 435.5 Open

None from this section. The forms where `tsc` reads an alias as
a `string` and the checker rejects are backlog item 87.

### 435.6 Phase Review

Two rounds of the coding agent and one review: CRITICAL 0,
MAJOR 0, MINOR 3.

- 1,463 programs on the pattern positions: 692 stop at the pin
  and run now, 461 run with the output of the pin, and 310 have
  the same rejection. 121 `RegExp` patterns and 170 programs
  with `string` and `RegExp` arguments only equal the pin. 134
  programs that stop at the pin run in the ship tier with the
  output of the dev tier. The emitted C of 34 programs is
  byte-equal to the pin.
- An alias has the result of the same text as a `string`, as a
  pattern and as a replacement, for `.`, `$1`, `$&`, `$$`, the
  empty text, a character outside the BMP, and a combining
  sequence.
- MINOR 1 and 2, the test file: an assertion compared a list
  with itself, and one test ran `a602` in the three tiers as
  the corpus harness does. Round 2 removed both; the production
  diff is equal before and after it.
- MINOR 3, at the pin: three more forms that `tsc` accepts and
  the checker rejects (backlog item 87).

Gate, on the tree of round 1:
`gate full d4272e56… dirty:5 debug 4803/0/10 release 4780/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0`.
Round 2 changed the test file only; the test ran three times
after it. The Linux and Windows gates did not run.

Red at the pin `d4272e56`: `a602` stops the build with a
verifier error (`i32`, expected `i64`). `check` and `run` of
the 1,469 existing files equal the pin; the emitted C of the
640 existing accept entries is byte-equal.

