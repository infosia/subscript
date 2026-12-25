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

### 413.3 Open

1. A `boolean` result slot of a runtime call is an `int32_t` SSA
   value, and the call gets its address: array `pop`, `shift`, and
   `at`, `Map` `get` and `getOr`, the iteration of a `Map` and a
   `Set`, and a Worker receive (`codegen/src/cemit/intrinsic.rs`,
   `collection.rs`, `iterator.rs`, `worker.rs`). The runtime writes
   one byte. The slot starts at 0, so a little-endian target reads
   the correct value: dev, ship, and `node` are equal for each form
   that the review ran. A big-endian target reads a wrong value. Rule
   3 does not see these addresses. MINOR; no big-endian target exists.
2. A lambda with a `boolean` parameter has the C definition
   `int32_t a0`, and the call goes through a function pointer type
   with `bool`. The outputs are equal on arm64 macOS; the review read
   the code that clang emits for x86-64 Linux and arm64 Linux. MINOR.
3. A marshaled temporary is read through a pointer to its header
   type, and a coroutine frame is read through its prefix type
   (`marshal.rs`, `graph.rs`, `intrinsic.rs`). No wrong value is
   measured. MINOR.
4. No gate test compares the emitted C with the pin (acceptance item
   4 is a measurement). MINOR.

### 413.4 Phase Review

Form.

- `EmissionIndex` holds the set of the locals of a function whose
  address the function takes. It is computed one time for each
  function.
- `local_storage_ctype` gives such a local the C type of its type
  (`bool` for a `boolean`), and each other local its value type. The
  declarations of a function and of an async or a generator frame
  call it.
- `LoadLocal`, `StoreLocal`, and a load or a store through a folded
  address convert between the storage type and the value type.
- `verify_local_address` compares the storage type with the pointee
  type of the result at each emitted address of a local. A
  difference is an internal error.
- An addressed `boolean` local is not promoted to an SSA value.
- A global has the field type `bool` and needs no change.

Measured.

| Item | Result |
|---|---|
| Red, `a558` on the ship tier at the pin | `clean` for `b3(false)`; `6 5`, `6 5`, `0 5` for the three optional parameter forms (dev: `dirty 1`; `5 5` each) |
| `a558` | dev, ship, interpreter, and `node` equal the golden |
| The emitted C of 512 accept entries, the pin against the new build | 430 byte-equal; 2 differ, `a558` and `a526` (an addressed `boolean` in an async frame); 80 do not emit from one copied file |
| Each `T* p = &X;` in the emitted C of the accept entries | 291 addresses, 0 with two types (the C of the pin for a probe: 11 of 11) |
| The review matrix: 17 types in 15 forms, and 30 more forms | dev, ship, and `node` equal |
| Emission, one function with N accesses and a lambda at its end, debug CLI, no C compiler, user time | N = 2,000: 1.2 s to 1.4 s; N = 8,000: 3.9 s to 4.8 s (a scan for each access: 2.4 s to 2.6 s and 16.9 s to 23.3 s) |
| `tools/gate.sh full` | `debug 4640/0/10 release 4617/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0` |
| `tools/hygiene.sh` | exit 0 |

Rounds. Two codex rounds (gpt-6.1-sol, medium): the form (5 min),
and the review items (4 min). One start of round 2 stopped at the
file list, which did not name `codegen/src/cemit.rs`.

Phase Review: a fresh reviewer read the cumulative diff of round 1.
CRITICAL 0, MAJOR 0, MINOR 6.

- Three more forms give a wrong value on the ship tier at the pin
  and the correct value now: a flag set in a loop before a `break`,
  two `boolean` locals that a lambda exchanges, and an optional
  `boolean` parameter.
- MINOR, fixed. `local_storage_ctype` read each instruction of the
  function at each load and store.
- MINOR, fixed. The test of acceptance item 2 passed with no
  addressed local, and one function satisfied the check for another.
- MINOR, fixed in the contract. Acceptance item 4 named a comparison
  with the pin that a test cannot make. It is a measurement.
- MINOR, fixed: the texts of the tracking note.
- MINOR, open: §413.3 items 1 to 3.
- The corrections of round 2 have no second review. No review ran a
  compiler other than Apple clang, or the Linux and Windows hosts.
