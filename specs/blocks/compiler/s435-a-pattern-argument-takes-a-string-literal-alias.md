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
   equal. The test names the methods that reject a string
   pattern. The cost is stated and measured.
3. `check` and `run` of each `.ts` of `corpus/` and `examples/`
   equal the pin; the emitted C of each accept entry is
   byte-equal.
4. `tools/gate.sh full`: exit 0.
