<!-- §413 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 413. A local has the C type that its address points to

*(Added 2026-12-25.)* Origin: the Phase Review of §412.

Problem, measured at `0c6614ca` with the debug CLI on arm64 macOS.

```ts
function b3(start: boolean): string {
  let dirty = start;
  let n: i32 = 0;
  const touch = (): void => { n += 1; dirty = true; };
  touch();
  if (dirty) { return `dirty ${n}`; }
  return "clean";
}
export function main(): void { print(b3(false)); }
```

| Tier | Output |
|---|---|
| dev (`run`) | `dirty 1` |
| `node` | `dirty 1` |
| ship (`build`) | `clean` |
| ship, the emitted C compiled with `-fno-strict-aliasing` | `dirty 1` |

1. **The ship tier reads an old value of a `boolean` local after a
   lambda stores to it.** A typical program reaches it: a flag that a
   callback sets.
2. **The cause is the C type of the local.** `value_ctype`
   (`codegen/src/cemit/emitter.rs`) gives a `boolean` local the C type
   `int32_t`. The address of the local has the type `bool*`. The
   emitted C is `int32_t l0; bool* v2 = &l0;`. The lambda stores
   through the `bool*`, and the function reads `l0` as `int32_t`. C11
   gives no meaning to that pair (6.5 paragraph 7), and `cc -O2` reads
   the value from before the call.
3. **The presence parameter of §406 is such a local.** With
   `const f = (): void => { x = 5; }; f();` in a function with
   `x?: u64`, the ship tier reads `x` as absent after the call.
4. **The result depends on the optimizer.** Four smaller shapes with
   the same C types print the correct value. No corpus entry reaches
   the wrong value, so the differential gate is green.
5. The store also writes one byte of a four-byte object. On a
   big-endian target the read gives 16777216 for `true`.
6. `i8`, `u16`, an enum, and `f32` locals have one C type for the
   value and for the pointee, and gave correct output.

### 413.1 Rules

1. **A local whose address the function takes has the C type of the
   pointee of that address.** For a `boolean` local that type is
   `bool`.
2. **A read of such a local converts the value** to the C type of an
   SSA value (`int32_t` for a `boolean`). A store converts the value
   to the C type of the local.
3. **The emitter verifies each address of a local.** If the C type
   of the local is not the C type of the pointee, the build stops
   with an internal error that names the local. No C is written.
4. **A local with no address taken keeps its C type.** A program
   with no such `boolean` local has the C of the pin.
5. **The dev tier and the interpreter do not change.**

### 413.2 Acceptance

1. **Red first.** An accept entry `a558`, `js-comparable: yes`. It
   has the program of the table; a `boolean` parameter that a lambda
   stores to; a `boolean` local that a lambda in a loop toggles; and
   an optional parameter that a lambda assigns, then `x ?? d`,
   `x ??= d`, and a presence test. Red at the pin: the ship tier
   prints `clean` for the first form.
2. A unit test on the emitted C: the local of the first form has the
   declaration `bool`, and its address is `&` of that local with no
   cast.
3. A unit test of rule 3: a LIR function with an address of a local
   whose type is not the pointee type gives the internal error. The
   test builds the violating form (core principle 9).
4. Rule 4. A unit test: a `boolean` local with no address has the
   declaration `int32_t`. A measurement that the Phase Review
   records: the emitted C of each accept entry, with a build of the
   pin and with the new build, differs only in an entry that has an
   address of a `boolean` local.
5. `tools/gate.sh full` passes. `a558` has no async function and no
   generator. If the LIR text snapshot moves, the round reports it.
