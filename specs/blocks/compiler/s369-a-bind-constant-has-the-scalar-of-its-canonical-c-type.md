<!-- §369 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 369. A `bind` constant has the scalar of its canonical C type

*(Added 2026-12-01.)* Origin: `specs/tracking/backlog.md` item 22
(§368.6 item 1, §364.6 item 9).

Problem, measured at `aef7c9ae`. The header `lib.h` includes
`types.h`, and `types.h` has these lines:

```c
typedef float GLfloat;
typedef unsigned int GLuint;
typedef GLuint GLbitfield;
typedef double Real;
```

1. **A constant of an included typedef is not in the mirror.** For
   each of these lines of `lib.h`, `bind` emits no declaration and
   gives no message:
   `static const GLfloat K = 0.5f;`,
   `static const GLuint MASK = 0xFFFFFFFFu;`,
   `static const GLbitfield BIT = 0x4000;`,
   `static const Real R = 0.25;`.
2. **A macro of such a type is not in the mirror**:
   `#define MK ((GLuint)3)` and `#define MF ((GLfloat)2.5f)`.
3. **The cause is the name of the type.** The emitter reads the
   scalar of a constant from the text of its C type
   (`constant_scalar`, `bindgen/src/emit/constant.rs`). A name of an
   included header is not an alias of the mirror, and it is not a
   name of a C scalar.
4. **One group of types has its scalar from the canonical type
   today**: `long`, `unsigned long`, `long long`, and
   `unsigned long long` (§365 rule 3a). In the same header,
   `typedef unsigned long GLsizeiptr;` in `types.h` and
   `static const GLsizeiptr SZ = 16;` give `declare const SZ: u64 &
   16;`.
5. **The other forms are correct today.** A constant of a typedef
   of the header itself has the alias (`LocalFlags & 2`). A constant
   of a local typedef of an included typedef has the local alias
   (`typedef GLuint MyFlags;` gives `type MyFlags = u32;` and
   `MyFlags & 1`). A constant of `uint8_t` or `size_t` has the type
   of the name.
6. **A scalar alias of the mirror is the same type as its scalar**
   for the checker. With `type Fl = u32;`, a `u32 & 4` constant is
   accepted in each `Fl` place (measured). A constant with the
   scalar as its `T` loses no use.

### 369.1 Rules

1. **The type `T` of a `bind` constant comes from three sources, in
   this order.** The first source that gives a type is the source.
   - The scalar alias of the mirror, if the C type is one (§364
     rule 9, §365 rule 3).
   - The type that a function signature gives the name of the C
     type (§364 rule 10).
   - The scalar of the canonical C type (rule 2).
2. **The scalar of a canonical C type is by its kind, its width,
   and its sign on the target.** `signed char`, `short`, `int`,
   `long`, and `long long` give `i8`, `i16`, `i32`, or `i64` by
   width. The unsigned type of each gives `u8`, `u16`, `u32`, or
   `u64` by width. `float` gives `f32`, and `double` gives `f64`.
   Each other canonical type gives no scalar: plain `char`, `_Bool`,
   an enum type, a pointer, `long double`, a 128-bit integer.
3. **One record of the constant holds the scalar of rule 2.** It
   replaces the record of the width of a `long` type (§365 rule
   3a). The C front end writes it, and the emitter reads it.
4. **The rule applies to a plain constant and to a macro.** They
   have the same record.
5. **`V` follows `T`** (§364 rules 9 and 10, §368 rule 9). The
   value function does not change.
6. **A constant whose name is declared `@subscript-external` type
   has the scalar of rule 2, not that name.** The mirror then
   depends on no declaration of another mirror.
7. **A function signature does not change.** A type name of an
   included header in a signature keeps its diagnostic.
8. **Each committed mirror is the output of `bind`**, and no
   committed mirror changes.

### 369.2 Acceptance

1. **Red first.** `bind` built at the contract pin gives a mirror
   with none of the six names of problems 1 and 2.
2. A `bindgen` test with `types.h` in a directory of the test and
   `lib.h` in memory (the form of
   `bindgen/tests/read_split_header.rs`). It checks each line:
   - `K` is `f32 & 0.5`, `MASK` is `u32 & 4294967295`, `BIT` is
     `u32 & 16384`, `R` is `f64 & 0.25`;
   - a negative constant of `typedef int GLint;` is `i32`;
   - `MK` is `u32 & 3` and `MF` is `f32 & 2.5`;
   - a constant of `typedef unsigned short GLushort;` is `u16`, and
     a constant of `typedef signed char GLbyte;` is `i8`;
   - a constant of `GLsizeiptr` keeps the type of §365 rule 3a on
     the host;
   - the controls of problem 5: a constant of a local typedef has
     the alias, a constant of a local typedef of an included
     typedef has the local alias, and a `uint8_t` constant is `u8`.
3. A test of rule 2 for each type that gives no scalar: a constant
   of an included typedef of `char`, of `_Bool`, of an enum type,
   and of `long double` is not in the mirror, and `bind` gives no
   error. The control is a `GLuint` constant in the same header.
4. A test of rule 6: with `/* @subscript-external GLuint */` and a
   function that takes a `GLuint`, the signature has `GLuint` and
   the constant has `u32`.
5. A test of rule 7: a function that takes a `GLfloat` with no
   external directive keeps the error of the pin.
6. The mirror of the test of item 2, with the function removed,
   passes `check` with a program that reads each constant in a
   place of its type.
7. The byte-identical regeneration tests pass with no change of a
   committed mirror, and each accept entry keeps its golden.
8. The tests of §364, §365, and §368 pass with no change of an
   expectation. The test of the record that rule 3 replaces moves
   to the new record: an `int` constant has `i32` there, where the
   old record had no value. *(Corrected 2026-12-01 after the Phase
   Review.)*
9. Cost: the new tests parse headers in memory with one small file
   on disk. No test starts a child process, except the `check` of
   item 6 if it needs one. The report states the wall time of
   `bind` on `corpus/interop/interop.h` at the pin and after.
10. `tools/gate.sh full` passes.

### 369.3 Sections this one amends

- §364 rule 10 and §365 rules 3 and 3a: rule 1 of this section
  gives the order, and rule 2 holds the `long` rule.
- §365 rule 4: an expression whose C type has no scalar by rule 2
  of this section is not in the mirror.
- §364.6 item 9 and §368.6 item 1 close.

### 369.4 Not in this section

- A type name of an included header in a function signature, a
  struct field, or a callback (rule 7). The `@subscript-external`
  directive is the form for it.
- A constant of plain `char`, `_Bool`, or an enum type.
- A corpus entry. The mirror form and the language do not change.

### 369.5 Phase Review

Form.

- A constant holds the language scalar of its canonical C type
  (`Constant::canonical_scalar`, `bindgen/src/clangfe.rs`). The C
  front end writes it from the kind and the size that clang gives.
  The record of the width of a `long` type is deleted.
- The emitter reads the name first and the record second
  (`constant_scalar`, `bindgen/src/emit/constant.rs`). The alias
  source is first in the two callers.

Measured.

| Item | Result |
|---|---|
| The six names of problems 1 and 2, before | None is in the mirror |
| The same, after | `K: f32 & 0.5`, `MASK: u32 & 4294967295`, `BIT: u32 & 16384`, `R: f64 & 0.25`, `MK: u32 & 3`, `MF: f32 & 2.5` |
| `T` and `V` against a C compiler (size, sign, value) for the review probes: GL types through two levels of include, `typedef const float`, `uint_least32_t`, `int_fast16_t`, `ssize_t`, `ptrdiff_t`, `intptr_t`, `uintptr_t`, `wchar_t`, `(size_t)-1`, and macros with a cast to each | Equal for each line |
| An array, a pointer, a value that is not finite, a 128-bit integer, `_Float16`, `long double`, a typedef of plain `char` | Not in the mirror; `bind` gives no error |
| The mirror of the review probe under `check`, each constant in a place of its type | No error |
| `bind` of `corpus/interop/interop.h` against the committed mirror | Byte-identical; 0.02 s |
| The new tests | 4 `bindgen` tests in 0.03 s; the `cli` test file in 0.73 s, with `check` in the process |

The wall time of `bind` at the pin is the 0.029 s of §368.5.

Phase Review (a subagent with no context, with a C compiler for the
types and the values): no CRITICAL, no MAJOR, 4 MINOR. Three are
fixed: the text of acceptance item 8, one comment of the emitter,
and the cost lines of two test files. The fourth is §369.6 item 1.

`tools/gate.sh full` on the tree before this record:

```text
gate full 5ea3478a892ae45eccd91b5e67ccef99f976e5d3 dirty:8 debug 4352/0/10 release 4329/0/10 skips 2/0 clippy 4/10/13 goldens-moved 0 exit 0
```

`tools/hygiene.sh`: exit 0.

### 369.6 Open

1. *(contrived)* A constant of an included `typedef int bool;` is
   not in the mirror. The name gives `boolean` by rule 1, and that
   type has no value form. In C the constant is an `int`.
2. The name comes before the canonical type (rule 1), so a `size_t`
   constant is `u64` on a target where `size_t` has 32 bits. The
   order is the order of §364 rule 10.
3. The items of §369.4.
