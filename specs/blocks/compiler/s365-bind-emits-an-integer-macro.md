<!-- §365 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 365. `bind` emits an integer macro

*(Added 2026-11-30.)* Origin: `specs/tracking/backlog.md` item 22
(§364.4).

Problem, measured at `6618c9ba`:

1. **`bind` does not emit an integer `#define`.** For a header with
   `#define LIMIT 16` the mirror has no `LIMIT`, and `bind` gives no
   message. A use of `LIMIT` is S016.
2. **A C header states many of its constants as macros.** A size
   limit, a version number, and a flag bit are each a common
   `#define`. The host cannot give them to a script without a
   second declaration of each one as a `static const`.
3. **`bind` records each macro of the main file and uses none**
   (`bindgen/src/clangfe.rs`, `Parsed::macros`): the name, and
   whether the macro is function-like. It has no value and no type.
4. §364 gives the mirror form and the checker rules for a constant
   with a type and a value.

### 365.1 Rules

1. **`bind` emits each object-like macro of the main file whose
   replacement is an integer constant expression**, in the form of
   §364 rule 1: `declare const NAME: T & V;`.
2. **The C front end gives the type and the value.** `bind` asks
   clang for the type and the value of the expression `(NAME)` at
   the end of the header. `bind` has no reader of its own for the
   tokens of a replacement. So `16` is an `int`, `1u << 3` is an
   `unsigned int`, `0xFFFFFFFFFFull` is an `unsigned long long`, and
   a macro that names other macros has their value.
3. **`T` is the sized integer type of the C type.** If the C type
   is a scalar alias of the mirror (`#define FLAGS_ALL
   ((Flags)~0u)`), `T` is the alias. If `bind` gives the C type a
   sized integer type in a function signature, `T` is that type
   (§364 rule 10). `V` is the value in that type.
3a. **A constant of `long`, `unsigned long`, `long long`, or
   `unsigned long long` has the sized type of its width and its
   sign on the target.** A constant has no position in the ABI, so
   its width alone gives its type. Measured: `UINT64_MAX` and
   `UINT64_C(5)` have the C type `unsigned long` on
   `x86_64-linux-gnu` and `unsigned long long` on
   `arm64-apple-macos` and `x86_64-windows-msvc`; a decimal literal
   above `INT_MAX` is a `long` on LP64 and a `long long` on Win64.
   With this rule each has the type `u64` or `i64` on the three
   targets. The rule applies to a macro and to a plain constant of
   §364 rule 10. A function signature does not change.
4. **Each other macro is not in the mirror, and `bind` gives no
   message for it**: a function-like macro, a macro with an empty
   replacement (an include guard), a macro that `#undef` removes
   before the end of the header, a replacement that is not an
   integer constant expression (a string, a floating value, an
   attribute, a type name), and an expression whose C type has no
   sized integer type by rules 3 and 3a (a `char`, a `_Bool`, an
   enum type, a pointer).
5. **A macro with the name of another declaration of the mirror is
   not emitted.** The other declaration stays.
5a. **A macro or a constant whose name is a reserved word of
   TypeScript is not emitted** (`#define true 1`). One function of
   the emitter states whether a name is a valid name of a mirror
   declaration, and the constant blocks of §364 rules 9 and 10 and
   the macro block read it.
6. **The macros are one block, in source order**, after the plain
   constants of §364 rule 10. A macro that the header defines again
   after an `#undef` is in the block one time, with its last value,
   at the place of its last definition.
7. **A header with no macro of rule 1 gives the same mirror as
   before.**
8. **Each committed mirror is the output of `bind`.**

### 365.2 Acceptance

1. **Red first.** At the contract pin, `bind` of a header with
   `#define LIMIT 16` has no `LIMIT`.
2. `bindgen` tests, each with a control constant in the same
   header:
   - rule 2: `16`, `(1u << 3)`, `0x10`, `-1`, `0xFFFFFFFFFFull`, a
     macro that names two other macros (`A | B`), a macro of an
     alias type, and the name of an enumerator;
   - rule 3a: `UINT64_MAX`, `UINT64_C(5)`, `INT64_MIN`, `4294967296`,
     `sizeof(int)`, a `static const long`, and a `static const
     unsigned long`. Each expectation is by the width of the type
     on the host of the test, and the test states the C type that it
     measured on each of the three gate hosts;
   - rule 4: each kind of the rule, and `bind` exits 0;
   - rule 5a: a header with `#define true 1` and `#define false 0`
     gives a mirror with neither, and the mirror passes `check`;
   - rule 5: a macro with the name of a function of the header;
   - rule 6: the order;
   - rule 7: the mirror of a header with an include guard only is
     equal to the mirror at the pin.
3. **`corpus/interop/interop.h` gains three macros**: a plain
   decimal value, a shift of an unsigned value, and a negative
   value. The mirror is regenerated. Its include guard is not in
   the mirror.
4. **An accept entry**, `corpus/accept/a516-interop-macro-constants.ts`:
   it prints each macro, one in an `i32` loop bound, one in a `u32`
   place with `|`, and the negative one. The golden is checked by
   hand.
5. `tsc -p tsconfig.json` accepts the mirrors and the entry.
6. The byte-identical regeneration tests pass. Each other accept
   entry keeps its golden.
7. Cost (core principle 15): the report states the wall time of
   `bind` on `corpus/interop/interop.h` at the pin and after. If the
   time after is more than twice the time at the pin, the round
   stops and reports.
8. The texts that state what `bind` emits are correct (the module
   documentation of `bindgen`, the tutorials, the generated text).
9. `tools/gate.sh full` passes.

### 365.2a Sections this one amends

- §364 rules 10 and 11: a plain constant of a `long` type has the
  type of rule 3a.

### 365.3 Not in this section

- A `float` or a `double` constant, as a `static const` or as a
  macro. The form of §364 rule 1 has an integer `V` only.
- A string macro.
- A function, a struct, or a type whose name is a reserved word of
  TypeScript. `bind` emits it, and the mirror is not valid. The
  behaviour is older than this section.
