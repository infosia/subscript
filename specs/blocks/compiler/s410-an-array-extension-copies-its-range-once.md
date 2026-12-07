<!-- §410 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 410. An array extension copies its range once

*(Added 2026-12-07.)* Origin: a downstream request with measured
sites (subscript-render, through subscript-typegpu), at `a92010d2`.

Problem, measured at `a92010d2` with the release CLI on this
repository's arm64 macOS 27.2.1 machine. The program of the request
builds a `u8[]` of 786432 bytes and times 7 copies, 4 rounds.

| Operation, 7 times | dev tier (`run`) | ship tier (`build`) |
|---|---|---|
| `src.slice(0)` | 33 ms to 48 ms | 37 ms to 47 ms |
| `for..of` and `push` in the script | 28 ms to 29 ms | 27 ms to 28 ms |
| `a.concat(b)`, two arrays of 393216 bytes | 37 ms to 42 ms | 35 ms to 63 ms |

1. **One `slice(0)` of 768 KiB takes about 5 ms.** That is about
   150 MB/s. A loop of `push` calls in the script is faster.
2. **The cause is `Context::array_extend`.** It calls
   `array_push_unmarked` once for each element. Each call does a
   liveness check, a capacity test, and a copy of one element. The
   capacity doubles from 4, so a copy of `n` elements allocates and
   copies the storage about `log2(n)` times.
3. **Each runtime extension uses this path.** The callers are
   `slice`, `concat`, `splice` (`runtime/src/arrops.rs`), and the
   array sink of a spread (`runtime/src/ffi/arrays.rs`). The three
   tiers call the same runtime functions, so the cost is the same on
   each tier.

### 410.1 Rules

1. **An extension of `n` elements reserves the storage once.** If
   `len + n` is more than `cap`, the new capacity is
   `max(len + n, g)`. `g` is the growth of `push`: 4 if `cap` is 0,
   else `2 × cap`. If the capacity or its byte size is not
   representable, the trap is `AllocationFailure`. The old elements
   move to the new storage
   with one memory copy. The old storage is released as a growth of
   `push` releases it.
2. **The `n` elements arrive with one memory copy** of `n × width`
   bytes.
3. **The rule is for each element type.** The copy is bytes. The
   handle fact and the write-marking of the elements are unchanged:
   one call of `mark_written_elements` for the extension (§356 rule
   14).
4. **A growth and an extension share one reserve routine.** `push`
   and the extension call it. The trap of borrowed storage (§323) and
   the release of the old storage are in that routine only.
5. **A failed reserve appends no element.** If the storage is
   borrowed, or the allocation fails, the trap occurs before the
   copy, and the extension returns false.
6. **The source range is not inside the storage of the receiver.**
   Each caller extends a fresh array. The safety contract of
   `array_extend` states it.
7. **Results do not change.** A `slice`, `concat`, `splice`, or
   spread gives the same elements and the same length as before. Only
   the capacity of the result changes.

### 410.2 Acceptance

1. **Red first.** A unit test in `runtime/src/context/` extends a
   fresh array by 5 elements of 4 bytes, and asserts `cap == 5`. It
   extends an array with `len == cap == 4` by 100 elements, and
   asserts `cap == 104`. At the pin the capacities are 8 and 128.
2. A unit test asserts rule 5. It extends an array whose storage is
   borrowed. The trap is `ArrayStorageBorrowed`, and the length is
   unchanged.
3. One accept entry, `js-comparable: yes`, asserts that a result of
   `slice`, `concat`, `splice`, and an array spread is a new array.
   A write to the result does not change the source, and a write to
   the source does not change the result. A `push` to the result
   after the copy grows it correctly. The element types are `u8`,
   `f64`, `string`, and a class. This entry also passes at the pin.
   Item 1 carries the Red.
4. Measured with the release CLI on this machine, on the dev tier
   and the ship tier: one `slice(0)` of the 786432-byte `u8[]` takes
   less than 0.5 ms, and one `concat` of two 393216-byte arrays takes
   less than 0.5 ms. The Phase Review records the numbers. The gate
   does not time it (core principle 15).
5. Each other test and each golden is unchanged.
6. `tools/gate.sh full` passes.

### 410.3 Sections this one amends

- None. No contract states the per-element path.

### 410.4 Not in this section

- A loop of `push` calls in the script. Its cost is the call per
  element.
- A copy into a typed view, or a copy that the host makes.

### 410.5 Open

- `array_extend` keeps a `checked_mul` trap that cannot fire after a
  successful reserve (`runtime/src/context/memory.rs`). MINOR,
  contrived.
- The doc of `array_reserve` does not state the meaning of
  `Some(true)`, `Some(false)`, and `None`. MINOR.
- In `a555`, the receiver of each `splice` is a temporary, so the
  entry does not compare the result with that receiver. No corpus copy
  has an exact capacity that is not a power of two, then a growth. The
  Phase Review probe covered it (dev and ship equal). MINOR.
- No unit test reaches the `AllocationFailure` path of rule 1. MINOR,
  contrived.

### 410.6 Phase Review

Form.

- `Context::array_reserve` (`runtime/src/context/memory.rs`) holds
  the growth: the capacity of rule 1, the borrow trap, the copy of the
  old elements, and the release of the old storage. `push` calls it
  with 1. `array_extend` calls it with `count`, then copies the range
  with one `copy_nonoverlapping`.
- `slice`, `concat`, `splice`, `flatMap`, and the spread sink did not
  change. Each extends a fresh array (rule 6).

Measured.

| Item | Result |
|---|---|
| Red (acceptance 1) at `e24b70d3` | capacities 8 and 128, expected 5 and 104 |
| Unit tests (acceptance 1, 2) | pass; the borrow test has a positive control |
| `a555` | dev, ship, interpreter, and node equal the golden |
| 7 × `slice(0)` of 786432 bytes, release CLI | dev 0 ms to 1 ms, ship 0 ms to 1 ms (was 33 ms to 48 ms) |
| 7 × `concat` of two arrays of 393216 bytes | dev 0 ms to 1 ms, ship 1 ms to 2 ms (was 35 ms to 63 ms) |
| 1000 × (`slice(0)` + `concat`), the Phase Review probe | 50 µs to 60 µs for each pair, dev and ship |
| Collection probe: `P[]` of 1001 objects, `slice`, `concat`, and spread, with churn, 200 rounds | dev and ship equal the value computed by hand |
| `tools/gate.sh full` | `debug 4620/0/10 release 4597/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit 0` |
| `tools/hygiene.sh` | exit 0 |

Phase Review: a fresh reviewer read the cumulative diff. CRITICAL 0,
MAJOR 0, MINOR 4 (§410.5).
