# subscript for C and C++ developers

subscript is a statically-typed scripting language for embedding in a
native application. Its syntax is a subset of TypeScript; its execution
and memory model are C-compatible: every language-visible struct has
the layout the platform C ABI gives the equivalent C struct, the host
controls each collection pause, and the host owns the main loop.
Scripts are trusted first-party logic. A host that runs content it did
not write adds an isolation boundary of its own.

This tutorial assumes C, not TypeScript. Every command and every output
below comes from a run against the repository as committed. The host of
those runs is `aarch64-apple-darwin` with Apple clang 21.

## Setup

From the repository root:

```sh
cargo build --offline --release -p subscript-cli
alias subscript=target/release/subscript
```

The binary has seven subcommands. Any other word is a usage error:

```text
$ subscript --help
subscript: unknown subcommand `--help`; usage: subscript <check|boundary|emit|bind|link-flags|build|run> ...
```

## The language in five programs

### 1. Hello

```ts
export function main(): void {
  print("hello from subscript");
}
```

```sh
$ subscript run hello.ts
hello from subscript
```

An `export function` of the entry module (the file you pass to `run`
or `build`) is an entry the host can call. `run` executes the
program under the development tier, a JIT; no C compiler runs. Exports
take parameters — "Step 5" below gives the exact rule and the C
signature.

### 2. Integers are sized, like yours

There is no floating-point-only `number`. The integer types are
`i8/i16/i32/i64`, `u8/u16/u32/u64`; floats are `f32/f64` (`f16` is
storage-only: it declares fields, elements and boundary parameters, and
arithmetic on it is an error). Conversions are explicit with `as` and
truncate the way a C cast does:

```ts
export function main(): void {
  const wide: i64 = 4000000000;
  const narrow: u8 = 255;
  const truncated: u8 = wide as u8;
  print(`wide=${wide} narrow=${narrow} truncated=${truncated}`);
}
```

```text
wide=4000000000 narrow=255 truncated=0
```

(4000000000 is 0xEE6B2800; its low byte is 0.)

### 3. Value structs and heap objects are distinct

`@ValueType` declares a value class: C struct layout, copied on
assignment and on every call, no heap involvement. A plain `class` is a
reference class: `new` allocates it in the Context (the arena your host
owns), and it is freed explicitly.

```ts
@ValueType
class Vec2 {
  x: f32;
  y: f32;

  constructor(x: f32, y: f32) {
    this.x = x;
    this.y = y;
  }
}

class Particle {
  position: Vec2;

  constructor(position: Vec2) {
    this.position = position;
  }
}

export function main(): void {
  const a: Vec2 = new Vec2(1.0, 2.0);
  const b: Vec2 = a;     // copy, like C struct assignment
  b.x = 9.0;
  print(`a.x=${a.x} b.x=${b.x}`);

  const particle: Particle = new Particle(a);
  print(`particle.x=${particle.position.x}`);
  Context.free(particle);  // optional, like free(); a host collection also reclaims it
}
```

```text
a.x=1 b.x=9
particle.x=1
```

A value class takes an alignment override, for the case where a device
format demands more than the natural alignment
(`specs/blocks/compiler.md` §62). `N` is 2, 4, 8, or 16, and it must be
at least the natural alignment:

```ts
@ValueType({ align: 16 })
class Vec3f {
  x: f32;
  y: f32;
  z: f32;

  constructor(x: f32, y: f32, z: f32) {
    this.x = x;
    this.y = y;
    this.z = z;
  }
}
```

The emitted C carries it on the first member, so `sizeof` and
`_Alignof` are the C compiler's answer, not the language's:

```c
typedef struct SubC1 SubC1;
struct SubC1 {
    _Alignas(16) float d3;
    float d4;
    float d5;
};
_Static_assert(sizeof(SubC1) == 16, "value class size");
_Static_assert(_Alignof(SubC1) == 16, "value class alignment");
_Static_assert(offsetof(SubC1, d3) == 0, "value class field offset");
_Static_assert(offsetof(SubC1, d4) == 4, "value class field offset");
_Static_assert(offsetof(SubC1, d5) == 8, "value class field offset");
```

The emitter writes `_Static_assert` lines that compare `sizeof`, `_Alignof`, and each
`offsetof`, so a layout that differs fails the C build (§179 rule 7).

### 4. Null is a checked union, not a segfault

The only union type is `Ref | null`, where `Ref` is a reference class,
an opaque handle, a function type, or a boundary struct pointer. The
compiler requires narrowing before member access. It is the null check
you write anyway, made mandatory:

```ts
class Node {
  value: i32;
  next: Node | null;

  constructor(value: i32, next: Node | null) {
    this.value = value;
    this.next = next;
  }
}

export function main(): void {
  const head: Node = new Node(1, new Node(2, null));
  let cursor: Node | null = head;
  let sum: i32 = 0;
  while (cursor != null) {
    sum += cursor.value;
    cursor = cursor.next;
  }
  print(`sum=${sum}`);
}
```

```text
sum=3
```

### 5. Async and coroutines, host-stepped

`async`/`await` exist without an event loop: each `await` suspends a
Context-owned frame. Your frame loop calls
`subscript_rt_ctx_async_step(ctx)` to append the existing parked frames
after ready jobs, then drain the ready queue in first-in, first-out order
(§94.1 rules 8 and 9).
Jobs that join the ready queue during the drain run in that step.
Frames that park during the drain wait for the next step.
`subscript_rt_ctx_async_pending(ctx)` counts ready jobs and parked frames
(§94.2), and it also counts a `Worker.receive` that can complete
(§349 rule 10). A local, an array, a field, or a global can hold an async handle.
Copies retain the frame; releases decrement its reference count and free
it at zero (§70.3). No background scheduler runs (see the
[TypeScript tutorial](tutorial-typescript.md#asyncawait-without-a-scheduler)).
A collection runs only on the thread of a host call, inside that call
(see the memory model below).
For a dispatch budget, use `subscript_rt_ctx_async_step_budget(ctx, max_dispatches)` (§168).
The report has `dispatched`, `pending`, `unfinished`, and `budget_exhausted` fields, each a `uint64_t`.
A zero budget runs no script and promotes no parked frame.
One dispatch runs to its next suspension, completion, or a trap.
The budget does not bound that segment's time. This API is no time limit.
Call the budgeted step once per frame. Work remains while `pending` is not zero.
After the step returns, the frame is a step boundary: the host can call
`subscript_rt_ctx_collect(ctx)` there (see the memory model below).

```c
/* In the host frame loop, after the async export call: */
subscript_rt_async_step_report report =
    subscript_rt_ctx_async_step_budget(ctx, 1000);
if (report.pending != 0) {
    /* Keep the checkpoint active for the next frame. */
}
```

Use `subscript_rt_ctx_visit_async_tasks(ctx, visitor, userdata)` to read each registered task (§169).
The callback receives `const subscript_rt_async_task_info*`. The record pointer lasts only for that callback.
The visit runs no script, changes no state, and allocates no Context memory. A null visitor returns zero.
Records arrive in `task_id` order. Context-local ids start at one and are never reused.
The record gives `task_id`, `awaited_task_id`, `state`, `kind`, `function_pos_id`, and `await_pos_id`.
Kinds are invocation (1), aggregate (2), group join (3), host operation (4), and worker receive (5).
The `create_pos_id` names the call site; host kicks and aggregates report 0.
A host operation reports its call site as `create_pos_id`, and zero function and await positions.
A waiting invocation can name a host operation: it waits for your completion call.
The `reserved` field is always 0. A prefix trap reports STOPPED immediately.

States are READY (1), PARKED (2), WAITING (3), ACTIVE (4), COMPLETE (5), and STOPPED (6).
An incomplete aggregate reports WAITING. Only a waiting invocation names an awaited task.
If `pending` is zero and `unfinished` is positive, visit the tasks and follow `awaited_task_id` to name blocked work.
Include `program.alloc.h` and resolve each position id through `subscript_alloc_positions[id]`.
Position id zero means no script site. Each tier owns its position ids.
The callback must not change or release the Context.

Alongside `await`, generator-shaped suspension is a `function*`
coroutine: each `next()` call advances exactly one step, which matches
driving script logic once per frame:

```ts
function* updates(): Generator<i32> {
  let position: i32 = 0;
  for (let step: i32 = 1; step <= 3; step += 1) {
    position += step * 2;
    yield position;
  }
}

export function main(): void {
  const update: Generator<i32> = updates();
  for (let frame: i32 = 0; frame < 4; frame += 1) {
    const result = update.next();
    if (result.done) {
      print(`frame=${frame} done`);
    } else {
      print(`frame=${frame} value=${result.value}`);
    }
  }
}
```

```text
frame=0 value=2
frame=1 value=6
frame=2 value=12
frame=3 done
```

Programs can span files: `import { f } from "./other"` works between
script files, with the usual `export` on the defining side
(`corpus/accept/a19-modules/` is the pinned example). The CLI follows
relative imports from the entry file automatically — `subscript check
main.ts` loads the whole program. A relative specifier (`./` or
`../`) resolves against the directory of the importing file: `./x` in
`sub/a.ts` names `sub/x.ts`, and `../math` in `game/child.ts` names
`math.ts`. A module is named by its path, so `a/util.ts` and
`b/util.ts` are two modules. A bare specifier names no file of the
program. There is no directory import, no path alias, and no package
lookup. An import of a file that does not exist is rejected at the
specifier:

```text
error[S100]: imported module `./sub/missing` is not among the program's files
 --> main.ts:1:19
  |
1 | import { y } from "./sub/missing";
  |                   ^
```

## The memory model: the host controls each collection pause

A collection of a Context runs only inside a call into that Context, on
the thread of that call. No collector thread exists. No collection
moves an object, so an address of script memory stays the same while
the object lives.

The host selects one of three levels. Each level is a host
configuration ([The collection mode](#the-collection-mode) gives the C
for each one):

| Level | Who decides | What happens | What it is for |
|---|---|---|---|
| Automatic (the default) | The Context | Script code has no release code. The Context reclaims unreachable memory at polls that the compiler places, and at the outermost exit of a host call. | Most hosts |
| Host-timed | The host | Mode 0. The host calls `subscript_rt_ctx_collect(ctx)` at a point it selects, for example between two frames. No automatic collection runs. | A frame loop with a fixed collection point |
| Manual | The script | Mode 0, and the host does not collect. Script code releases an object, array, function environment, or regex value at once with `Context.free(value)`. | An audio callback, a control step, or any place that allows no pause |

`Context.free` releases nothing for a regex literal or a function without an owned environment.
A copy of a function value shares its environment.

`Context.free` and a script `Context.collect()` are valid at each level.

These facts hold at each level:

1. No object moves, so a pointer that C holds keeps its address while
   the object lives.
2. A collection runs only inside a call into the Context, for example
   a script call, `subscript_rt_ctx_exit_script`, or
   `subscript_rt_ctx_collect`.
3. An automatic collection does not change what a program prints or
   where it traps. The three execution tiers agree byte for byte.
4. A program that never collects is correct, merely larger. A handle
   and a generator release themselves when their last holder releases
   them (§70, §176).
5. Cleanup of an external resource uses `using`, never reachability.
6. A value that crosses to the host follows your protocol. A host
   object behind a handle stays valid as long as you keep it (§142).
   Registered callback userdata stays a collection root while its
   registration lives (§14.4b, §111); see "Round-tripping script
   objects through the host" below.

The parts of the model:

- A **Context** is an owning arena your host creates and releases.
  Every `new` allocates in it.
- `Context.free(x)` releases its argument at once.
  It does not release what a field or an element refers to.
  A collection also reclaims an allocation that nothing reaches.
  `Context.free` accepts a reference-class instance, `Map`, `Set`, function value, `RegExp`,
  or dynamic array of an uncounted element type. For an array it
  releases two allocations, the header and the buffer, and the elements
  stay. `Context.free` does not accept a string. The last holder of a
  dynamic array of handles or generators releases it, and
  `Context.free` rejects it (§358).
- An automatic collection, `subscript_rt_ctx_collect`, and a script
  `Context.collect()` run the same mark-and-sweep over what script
  references can still reach. `Context.collect()` is the explicit
  collection: it runs where the script calls it.
- Releasing the Context frees everything it owns at once
  (`examples/context-per-scene/` uses one Context per scene for this).
- `using x = new T(...)` calls the hook at scope exit, in reverse
  declaration order, for a reference class that declares
  `[Symbol.dispose](): void` (`specs/blocks/compiler.md` §60). The
  hook runs at the natural end of the scope, at `return`, at `break`,
  at `continue`, and at the end of each loop iteration. A trap does
  not run it. Measured on a class whose hook prints and calls
  `Context.free(this)`:

  ```text
  open first
  open second
  work
  close second
  close first
  ```

- In the development tier, the runtime can retain and poison freed
  blocks so a stale reference traps instead of reading reused memory —
  an opt-in diagnostics mode
  (`subscript_rt_ctx_set_freed_handle_diagnostics`), bounded by a
  payload threshold and a byte budget. Call it before the first
  allocation; it returns 1 when it applied and 0 when it did not.
  **Ship-tier behaviour after a use-after-free or a double free is
  deliberately unspecified** (`corpus/trap/t22`, `t23`, their
  `tier-policy` headers). Treat memory-error detection as a
  development-tier facility, and run the dev tier over the same
  program.

The compiler also warns statically where growth, a use after free, or
a lost write is provable. Three codes exist (`compiler/src/warn.rs`):
`W002`, use of a variable after `Context.free` on the same straight
line; `W003`, freshly allocated callback userdata registered inside a
loop; `W004`, a value-type copy that is written through and never read.
`--deny-warnings` turns them into a failure, on `check`, `run` and
`build`:

```text
$ subscript check w02.ts --deny-warnings
warning[W002]: `token` is used after `Context.free(token)` without an intervening reassignment
 --> w02.ts:18:12
   |
18 |   print(`${token.value}`);
   |            ^
   = rule: A use of a local after `Context.free(local)`, with no reassignment between them, reads a freed object.
warning: 1 warning(s)
```

At runtime, the host can watch the same quantities.
`subscript_rt_ctx_live_bytes` / `_live_allocations` / `_reserved_bytes`
report the Context's memory. `subscript_rt_ctx_visit_live_allocations`
walks every live allocation with its class and allocation-site ids
(`specs/blocks/compiler.md` §18.2d, §21.2). Between script calls,
`subscript_rt_ctx_collect` runs the same collection that
`Context.collect()` reaches. The count is equal in the two tiers only
directly after an explicit collection. Between explicit collections it
depends on where the automatic collections ran (§342 rule 20). The
byte figures are not equal in the tiers, because the tiers have
different allocators. "Step 6" below resolves those ids to names and source
positions.

### The collection mode

`subscript_rt_ctx_set_collection(ctx, mode, min_headroom_bytes)` sets
the mode and the minimum headroom (§346 rule 3):

| Mode | Effect |
|---|---|
| 0 | Off. No allocation requests a collection, and the outermost exit runs no failed-task check. Context memory returns only at `subscript_rt_ctx_collect`, a script `Context.collect()`, `Context.free`, or the Context release. An async handle or a generator frame is freed when its last holder releases it (§70, §176). |
| 1 | Automatic, the default. An allocation that makes a collection due requests a collection. The next poll, or the outermost exit, runs it. |
| 2 | Each poll and each outermost exit collects. Use it in tests only. |
| 3 | The step stress mode. Each poll and each outermost exit runs one pause of a [collection in steps](#a-collection-in-steps), and each end checks the mark. Use it in tests only. |

A collection becomes due when the bytes allocated since the last
collection exceed the larger of the live bytes after it and the minimum
headroom (§346 rules 1, 2, and 2a). The count and the minimum headroom
are bytes that the program allocates. The ship tier can hold up to the
size-class capacity for them: at most twice the request plus 16 bytes,
and a header of 16 bytes for each block. `Context.free` subtracts the
request of each block that it releases. An array releases two blocks,
the header and the buffer. Each collection sets the count to zero. The
default minimum headroom is 16 MiB. A
`min_headroom_bytes` of 0 keeps the default. The call runs no
collection, so it keeps the count and the live bytes after the last
collection. In mode 1 the call requests a collection if the count is
above the new limit. Thus a host that switches the
mode at each frame gets the same collections as a host that keeps mode
1. The call returns 0. It returns -1 for an unknown mode, or while a script
call is on the stack. A worker Context takes the mode and the headroom
of its parent when it starts.

**Automatic** is the default, and there is nothing to configure.
Bracket each export call, so that the outermost exit collects
(§342 rule 8a; [The outermost exit](#the-outermost-exit)):

```c
subscript_rt_ctx_enter_script(ctx);
subscript_export_update(ctx);
subscript_rt_ctx_exit_script(ctx);            /* a requested collection runs here */
```

**Host-timed** keeps mode 0 and collects at a point that the host
selects:

```c
subscript_rt_ctx_set_collection(ctx, 0, 0);   /* once, after subscript_rt_ctx_new */
/* each frame: */
subscript_rt_ctx_enter_script(ctx);
subscript_export_update(ctx);
subscript_rt_ctx_exit_script(ctx);
subscript_rt_ctx_collect(ctx);                /* at the frame boundary */
```

`subscript_rt_ctx_collect(ctx)` requires script depth 0. Call it
between script calls, outside the `enter`/`exit` bracket, and never
from host code that a script call reaches. Call it on the thread of the
Context (§18.2d; Step 9). The cost is a mark-and-sweep. It grows with
the live data, not with the allocations since the last collection
(§22.2, §22.4 criterion 4). It is one pause. To divide the mark into
pauses, use the host-timed step of
[A collection in steps](#a-collection-in-steps).

**Manual** sets mode 0 where no pause is allowed. The script releases
with `Context.free`. This host uses mode 0 around one time-critical
callback, and the automatic level at other times:

```c
subscript_rt_ctx_set_collection(ctx, 0, 0);   /* no collection in the callback */
subscript_rt_ctx_enter_script(ctx);
subscript_export_processAudio(ctx);
subscript_rt_ctx_exit_script(ctx);
subscript_rt_ctx_set_collection(ctx, 1, 0);   /* automatic again */
```

### A collection in steps

In the ship tier, the mark of an automatic collection runs in steps
(§356). One collection is then a cycle of pauses: a start, mark steps,
and an end. Script code runs between two pauses. The start takes the
roots. A step marks blocks until it has read its budget of words. The
end reads the roots again and marks with the budget. If mark work is
left after the budget, the pause is a step, and the next pause tries the
end again. If no mark work is left, the end releases the large objects
that have no mark. Then the sweep runs in sweep steps after the end
(§357). A sweep step reads at most 5 block slots for each word of the
budget: 250,000 slots with the default budget. In mode 3 a sweep has at
most 8 sweep steps, so a step of a large heap can read more slots. No
cycle starts while a sweep is in progress.
The time of a step follows the budget, not the size of the live data. In mode 1 the
steps follow the allocation and the stores of references (§356 rules 6
and 6b): a program that changes references and does not allocate also
ends its cycle. The sweep steps also follow the allocation, so that the
sweep ends before the next cycle starts. If the program allocates faster,
each poll and each outermost exit runs one sweep step until the sweep
ends (§357 rule 9).

While a sweep is in progress, `subscript_rt_ctx_live_bytes` and
`subscript_rt_ctx_live_allocations` include the objects that the sweep
did not reach yet. The program cannot reach these objects. The limit of
the next collection is set when the sweep ends, to the value that a
sweep in one pause gives.

`subscript_rt_ctx_set_collection_step(ctx, budget_words)` sets the
budget. The unit is the word of 8 bytes that the mark tests (§353 rule
5). The default is 50,000 words. In the measurement of §356, a step of
that budget took 0.3 to 0.85 ms. A budget of 0 makes each collection one
pause. The call returns 0. It returns -1 while a script call is on the
stack. If a cycle is in progress, the new budget applies to its next
step, and a budget of 0 ends the cycle at the next poll. A worker
Context takes the budget of its parent when it starts.

These collections are one pause at each budget:

- An explicit collection: `subscript_rt_ctx_collect` and a script
  `Context.collect()`.
- The failed-task check of the outermost exit (§342 rule 14).
- Each collection of mode 2.
- Each collection of the dev tier and of the interpreter. These tiers
  have no step form, and the budget has no effect there.
- Each collection of a ship Context that is created while
  `SUBSCRIPT_MARK_TRACE` is set (§356 rule 20b). The trace records the
  path to each block in one whole mark.

If a cycle is in progress, an explicit collection, the failed-task
check, and a collection of mode 2 end that cycle first, with no budget.
Then each of them runs one whole collection. If a sweep is in progress,
each of them completes the sweep in its pause first. A budget of 0 that
the host sets during a sweep completes the sweep at the next poll.

`subscript_rt_ctx_collect_step(ctx, budget_words)` runs one pause of a
cycle at a point that the host selects. If no cycle is in progress, it
starts one. If mark work is left, it runs one step. If no work is
left, or the last step left none, it runs the end. The mark of the end
has the budget, so the end can take more than one call: if mark work is
left after the budget, the call is a step. After the end, each call runs
one sweep step of at most 5 slots for each word of `budget_words`. It
returns 1 if a cycle or its sweep is in progress after the call, and 0
if the call completed the sweep. Each call after the start that returns
1 marks objects that had no mark or sweeps a part of the arena, so a
loop that calls it until it returns 0 ends. It returns -1 for a budget of 0,
while a script call is on the stack, and in mode 2 and mode 3. In the dev tier, and in
a Context with no step form, it runs one whole collection and returns 0.

The budget limits one pause (§417 rule 1). In automatic mode, one host
call can run more than one pause. For at most one pause per frame, use
mode 0 and one `subscript_rt_ctx_collect_step` call per frame (§417
rule 2).

The collection record holds `pauses` and `total_ns`. The host reads the
record at the start and at the end of the frame, with
`subscript_rt_ctx_exit_script` inside that span. The difference of
`pauses` gives the pause count for that frame. The difference of
`total_ns` gives their total time in nanoseconds.

This host of the host-timed level starts a cycle each 60 frames and runs
one pause in each frame until the call returns 0:

```c
subscript_rt_ctx_set_collection(ctx, 0, 0);   /* once, after subscript_rt_ctx_new */
int32_t cycle = 0;
for (uint64_t frame = 0; running; frame += 1) {
    subscript_rt_ctx_enter_script(ctx);
    subscript_export_update(ctx);
    subscript_rt_ctx_exit_script(ctx);
    if (cycle == 1 || frame % 60 == 0) {
        cycle = subscript_rt_ctx_collect_step(ctx, 50000);   /* one pause */
    }
}
```

End each cycle that you start. While a cycle is in progress, a store of
a reference to an object that has no mark puts that object in the work
of the mark, one time for each object (§356 rule 10). Until the end,
objects that the program drops stay, because the sweep is after the end. A
change to mode 0 keeps a cycle or a sweep that is in progress, and no
poll serves it. `subscript_rt_ctx_collect_step` or
`subscript_rt_ctx_collect` ends it.

### The time of a collection

`subscript_rt_ctx_collection_stats(ctx, &stats)` writes a
`subscript_rt_collection_stats` record of `uint64_t` fields (§353). The
record holds the counts of the automatic and the explicit collections
and the times in nanoseconds (`total_ns`, `max_ns`, `last_ns`). It also
holds the words that the mark read (`last_words_read`, `max_words_read`)
and the live bytes after the last collection. `pauses` counts the pauses.
`subscript_rt_ctx_reset_collection_stats(ctx)` sets each field to zero.
Call both between script calls. `max_ns` is the longest
single collection since the last reset. `max_ns` and `max_words_read` can
come from different collections.

Six fields of the record are of the
[collections in steps](#a-collection-in-steps) (§356 rule 17 and §357
rule 13):

| Field | Meaning |
|---|---|
| `mark_steps` | The mark steps: each pause that is not the start or the end of a cycle. |
| `forced_ends` | The cycles that became late. The program allocated more than one limit since the start of the cycle, so from there each poll and each outermost exit ran one step, with the budget, until the end. |
| `max_pause_words_read` | The largest count of words that one pause read. |
| `sweep_steps` | The sweep steps: each pause after the end of a cycle that releases the objects in a part of the arena. |
| `max_pause_slots_swept` | The largest count of block slots that one pause swept. A collection that sweeps in its own pause counts each slot in that pause. |
| `late_sweeps` | The sweeps that became late. The program allocated up to the start of the next cycle before the sweep ended, so from there each poll and each outermost exit ran one sweep step, with the budget, until the sweep ended. |

For a cycle in steps, `last_ns` and `max_ns` are the time of one pause:
the start, one step, the end, or one sweep step. `total_ns` is the sum
of the pauses. `automatic_collections` counts the cycles that ended.
`last_words_read` and `max_words_read` are of one whole cycle.
`last_live_bytes_after` is of the last sweep that ended. A collection
with no steps is one pause. In the dev tier, `mark_steps`, `forced_ends`,
`sweep_steps`, and `late_sweeps` stay zero.

The record is for one Context: the
collections of a Worker are not in it. An automatic collection inside an
export call is in the record. For one program, the word counts of the dev
tier and the ship tier are not equal: the ship tier reads the payload of
a size class. A debug build of the runtime is slower, so read times from
a release build. This host reads the longest pause of one frame:

```c
subscript_rt_collection_stats stats;
subscript_rt_ctx_reset_collection_stats(ctx);  /* at the start of the frame */
subscript_rt_ctx_enter_script(ctx);
subscript_export_update(ctx);
subscript_rt_ctx_exit_script(ctx);
subscript_rt_ctx_collection_stats(ctx, &stats);
printf("collections=%llu longest pause=%llu ns\n",
       (unsigned long long)stats.automatic_collections,
       (unsigned long long)stats.max_ns);
```

### The outermost exit

Bracket each export call with `subscript_rt_ctx_enter_script` and
`subscript_rt_ctx_exit_script` (§342 rule 8a). An export does not mark
the exit by itself. Two operations run at `subscript_rt_ctx_exit_script`
only, when it takes the script depth to 0:

- The collection that an allocation requested runs there. An export
  with no loop and no call has no poll, so without the bracket its
  memory is not reclaimed across calls. Measured in the ship tier with
  mode 1: 10,000 calls of an entry that allocates in straight-line code
  left 83,530,016 live bytes with no bracket, and 16 with it.
- The report of a failed task that nobody awaits. If a collection
  releases the last holder of a task that failed and that no `await`
  observed, the Context records the failure. At an outermost exit, the
  Context then traps with `UncaughtException` at the throw position.
  The Context reports the task with the lowest id, and drops the other
  records (§342 rules 12 to 15).
  While a failed task stays held and unobserved, the check runs at
  outermost exits 1, 3, 7, 15, and so on, and then once each 1,024
  exits.

### A pointer that the host borrows

A pointer that the host receives as a borrow ends when the foreign
call returns. Copy what you keep (§28 rule 2, §323 rule 1, §342 rule
19). This applies to:

- the data pointer of an array that the script passes;
- a string view that the script passes;
- a struct that the script passes as script memory;
- a pointer that the script passes to a function that completes later
  with a `subscript_rt_completion`. The pointer ends when that function
  returns, not when you complete the operation.

A collection runs only inside a script call or a collection call, so
the pointer stays valid while the foreign function runs. After it
returns, the next script code can collect or change the object.

## Embedding subscript in your host, step by step

The finished version of everything below is
[`examples/host/`](../examples/host) — a complete C host over a small
engine facade. This section builds the minimal one.

### Step 1 — the script

```ts
// hello.ts
export function main(): void {
  print("hello from subscript");
}
```

The module defines `subscript_init`, which must run once per Context
before any export. It defines `subscript_export_main` for the exported
`main`.

### Step 2 — the host

```c
/* main.c */
#include "program.h"

#include <stdio.h>

int main(void) {
    /* 1. One Context owns every script allocation. */
    subscript_rt_context* ctx = subscript_rt_ctx_new();

    /* 2. Run the module initializer once, then any exported entry. */
    subscript_init(ctx);
    subscript_export_main(ctx);

    /* 3. A trap kind of 0 means the run completed without a fault. */
    if (subscript_rt_ctx_trap_kind(ctx) != 0) {
        uint64_t message_len = 0;
        const uint8_t* message = subscript_rt_ctx_trap_message(ctx, &message_len);
        fprintf(stderr, "script trapped: %.*s\n", (int)message_len, message);
        subscript_rt_ctx_release(ctx);
        return 1;
    }

    /* 4. print() output accumulates in the Context; the host drains it. */
    uint64_t out_len = 0;
    const uint8_t* out = subscript_rt_ctx_stdout(ctx, &out_len);
    fwrite(out, 1, (size_t)out_len, stdout);

    /* 5. Releasing the Context frees every script allocation at once. */
    subscript_rt_ctx_release(ctx);
    return 0;
}
```

Nothing unwinds across the C boundary. A script can catch its own
exceptions, but an exception that no script handler catches becomes a
trap before control returns to C (`compiler.md` §115.4). A script
fault records a trap in the Context and returns. "Step 6" holds the
trap surface.

### Step 3 — build and run, one command

```sh
$ subscript build --source hello.ts --host main.c -o out --run
hello from subscript
```

`build` emits the script's C, compiles it together with your `main.c`,
links the runtime static library, and (with `--run`) executes the
result. `build` writes the generated standalone `main` only when you
pass no `--host` file, so your `main` is the program's `main`.

The output directory is `-o`. Without `-o`, `build` writes a
`subscript-build` directory beside the source file, never into the
current directory.

The toolchain is clang on a Unix host, and MSVC `cl` on Windows. `$CC`
selects the compiler, and the CLI probes it for `_Float16` support
before it uses it:

```text
$ CC=./notaclang.sh subscript build --source hello.ts -o out --run
subscript: internal lowering error: $CC is set to `./notaclang.sh`, but that compiler cannot compile x86 `_Float16`; set $CC to a capable clang (compiler.md §8.3 and §11a)
```

`build` and `link-flags` find the runtime archive and include directory
in this order: `--runtime-lib` / `--runtime-include`, then
`SUBSCRIPT_RUNTIME_LIB` / `SUBSCRIPT_RUNTIME_INCLUDE`, then the in-repo
default. Outside the repository with neither, both exit 2 and name all
three mechanisms.

### Step 4 — or integrate with your own build system

Your build owns the final link; subscript hands it what the link needs:

```sh
$ subscript emit hello.ts --no-entry -o gen/
$ subscript link-flags
-I/path/to/subscript/runtime/include
/path/to/subscript/target/release/libsubscript_runtime.a
-Wl,-dead_strip
```

The first two `link-flags` lines are absolute paths on the host that ran
the command. The first is the include directory that holds the generated
`subscript_runtime.h`. The second is the runtime static archive. This
host is macOS and needs no system library. `link-flags` adds
`kernel32 ntdll userenv ws2_32 dbghelp` on Windows and
`m dl pthread rt util gcc_s c` on Linux (`codegen/src/ship.rs`;
`specs/blocks/compiler.md` §11b). `--cc msvc` prints the include path
as `/I`; the library path is the one this host built.

The last line is the linker flag that removes unreferenced code
(`specs/blocks/compiler.md` §192): `-Wl,-dead_strip` on macOS,
`-Wl,--gc-sections` on Linux, and `/OPT:REF` with `--cc msvc`.
`/OPT:REF` is a linker option, so put it after `/link` on the `cl`
command line. Without the flag, the executable keeps runtime code that
the program never calls. The flag keeps every symbol that the link
references. If your host finds a symbol by name at run time (`dlsym`),
pass your own linker flag that keeps that symbol.

`emit --no-entry` writes three files into `gen/`:

- `program.c` — the whole program, C11. Compile it as C, with the
  contracted flags `-std=c11 -O2 -fwrapv -ffp-contract=off`
  (`/std:c11 /O2 /fp:strict` under MSVC).
- `program.h` — the checked host entry declarations. Include it from the host.
- `program.alloc.h` — the generated tables that turn a `class_id` and a
  `pos_id` into a class name and a TypeScript source position.

Without `--no-entry`, `emit` also writes `entry.c`, a standalone `main`
that runs `subscript_export_main` and drives async exports to
completion. Drop it when your host supplies `main`.

The whole path, run end to end:

```sh
cc -std=c11 -O2 -fwrapv -ffp-contract=off \
   -Igen $(subscript link-flags | head -1) \
   gen/program.c main.c \
   $(subscript link-flags | tail -n +2) \
   -o frame
```

**A C++ host.** `program.h` carries `extern "C"` guards, so a
C++ translation unit includes it directly. Compile `program.c` with the
C compiler, then link its object into the C++ build. The program header
owns every host entry declaration:

```c++
#include "program.h"
```

```sh
cc  -std=c11 -O2 -fwrapv -ffp-contract=off -Igen $(subscript link-flags | head -1) \
    -c gen/program.c -o gen/program.o
c++ -std=c++17 -O2 -Igen $(subscript link-flags | head -1) \
    host.cpp gen/program.o $(subscript link-flags | tail -n +2) -o cpphost
```

### Step 5 — host-callable exports: the parameters a host passes

Each function that the entry module exports is a host entry, and it
must be **host-callable** (`specs/blocks/compiler.md` §59, §61, §129).
An export of any other module is for script imports only and gets no
C symbol. A function is host-callable when three things hold:

1. It is synchronous, or it is `async` with no parameter.
2. It returns `void`.
3. Every parameter is a boundary scalar, an opaque handle, or a
   wire-mapped (`CEnum`) string alias.

For every host-callable export the ship tier emits
`void subscript_export_<name>(subscript_rt_context* ctx, ...)`, with the
parameter C types from the boundary kind record. The wrapper converts
each parameter to the internal C type the function body uses. The types,
measured from the emitted C:

| subscript type | C parameter type |
|---|---|
| `i8` / `u8` | `int8_t` / `uint8_t` |
| `i16` / `u16` | `int16_t` / `uint16_t` |
| `i32` / `u32` | `int32_t` / `uint32_t` |
| `i64` / `u64` | `int64_t` / `uint64_t` |
| `f16` | `uint16_t` (the binary16 bits) |
| `f32` / `f64` | `float` / `double` |
| `boolean` | `bool` |
| opaque handle | `void*` |
| wire-mapped alias | `int32_t` |

So this script:

```ts
let total: i32 = 0;

export function step(frame: i32, dt: f32, paused: boolean): void {
  if (paused) {
    print(`frame=${frame} paused`);
    return;
  }
  total += frame;
  print(`frame=${frame} dt=${dt} total=${total}`);
}

export function main(): void {
  step(0, 0.5, false);
}
```

emits this wrapper:

```c
void subscript_export_step(subscript_rt_context* ctx, int32_t a0, float a1, bool a2) {
    int32_t c2 = a2;
    sub_f1(ctx, a0, a1, c2);
}
```

and the host calls it with the frame's real data:

```c
#include "program.h"

#include <stdint.h>
#include <stdio.h>

/* program.h owns the checked declaration of subscript_export_step. */

static void hostPrintLine(void* userdata, const uint8_t* line, uint64_t len) {
    (void)userdata;
    fwrite(line, 1, (size_t)len, stdout);
    fputc('\n', stdout);
}

int main(void) {
    subscript_rt_context* ctx = subscript_rt_ctx_new();
    if (ctx == NULL) {
        return 2;
    }
    subscript_rt_ctx_set_print_observer(ctx, hostPrintLine, NULL);

    subscript_rt_ctx_enter_script(ctx);
    subscript_init(ctx);
    subscript_rt_ctx_exit_script(ctx);

    for (int32_t frame = 1; frame <= 3; frame += 1) {
        subscript_rt_ctx_enter_script(ctx);
        subscript_export_step(ctx, frame, 0.25f, frame == 2);
        subscript_rt_ctx_exit_script(ctx);
        if (subscript_rt_ctx_trap_kind(ctx) != 0u) {
            break;
        }
    }

    subscript_rt_ctx_release(ctx);
    return 0;
}
```

```text
$ subscript build --source frame.ts --host host.c -o out --run
frame=1 dt=0.25 total=1
frame=2 paused
frame=3 dt=0.25 total=4
```

**A handle that you give to a script transfers no ownership**, by any
route: an entry parameter, a foreign-call result, or a field or element
of a struct that you fill. The script can copy it, keep it, and use it
in a later call. You keep the
object valid while any script code of that Context can use the handle;
a script object that holds the handle keeps nothing alive on your side
(`compiler.md` §142).

**An export that misses the rule is still a legal script function.** It
gets no C symbol, and in-script callers reach it as before. Two
examples, both measured: `export function label(name: string): void`
and `export function score(): i32` produce no
`subscript_export_` wrapper, and the program still calls them from
`main`. The same holds for a parameter of a value class or a reference
class. An exported `async` function with a parameter is rejected
outright:

```text
error[S100]: entry export `warm`: async host entries cannot have parameters; target `warm` in `warm.ts`
```

**A wire-mapped alias parameter validates before the body runs.** A
`CEnum` alias is a string-literal union with a C integer table
(`specs/blocks/compiler.md` §50, §61). The wrapper checks the value the
host passed, and an unmapped value traps with the alias name:

```c
void subscript_export_configure(subscript_rt_context* ctx, int32_t a0, int32_t a1) {
    if (!(a0 == 16 || a0 == 23 || a0 == -7)) { subscript_rt_trap_wire_enum(ctx, (const unsigned char*)"SubWireMode", 11ull, a0, 6u); return; }
    sub_f0(ctx, a0, a1);
}
```

**Zero-argument async exports stay host-callable.** The wrapper starts
the coroutine and returns at the first `await`; your loop then steps it
(Step 8 and "The rules a host must know"):

```c
void subscript_export_warmup(subscript_rt_context* ctx) {
    void* frame = sub_f1(ctx);
    if (*(const uint32_t*)ctx != 0u) return;
    subscript_rt_async_kick(ctx, frame, sub_f1_resume);
}
```

### Step 6 — traps: what the host reads, and what survives

A script fault is a **trap**: an out-of-range index, integer division
by zero, a checked `as` that fails, or a failed allocation.
[`TrapKind`](../runtime/src/trap.rs) lists the trap kinds.
A trap stops the entry that raised it. It never unwinds
across the C boundary, and it never raises a signal.

The Context records the **first** trap of a run and ignores later ones.
Three accessors read it after the call returns. Together they are the
`TrapReport` the in-repo runners print:

```c
uint32_t        subscript_rt_ctx_trap_kind(const subscript_rt_context*);
uint32_t        subscript_rt_ctx_trap_pos_id(const subscript_rt_context*);
const uint8_t*  subscript_rt_ctx_trap_message(const subscript_rt_context*, uint64_t* len);
```

`trap_kind` returns 0 when no trap is pending, and `TrapKind` starts at
1. **The return value of an entry cannot report a fault**: an entry
returns `void`, and a trapped non-`void` internal call returns the
zeroed value. Test `trap_kind`, or register a trap observer
(`subscript_rt_ctx_set_trap_observer`) that fires at the moment of the
fault, while your own frame state is still current
(`specs/blocks/compiler.md` §18.2, §18.2c).

**The Context survives the trap, and the host inspects it.** Measured,
on a script whose `readSlot(index)` reads `bank[index]` with a
three-element array:

```c
subscript_rt_ctx_enter_script(ctx);
subscript_export_readSlot(ctx, 7);
subscript_rt_ctx_exit_script(ctx);

if (subscript_rt_ctx_trap_kind(ctx) != 0u) {
    uint64_t len = 0;
    const uint8_t* message = subscript_rt_ctx_trap_message(ctx, &len);
    printf("host: trap kind=%" PRIu32 " pos_id=%" PRIu32 " message=%.*s\n",
           subscript_rt_ctx_trap_kind(ctx),
           subscript_rt_ctx_trap_pos_id(ctx),
           (int)len, message);
    printf("host: live allocations=%" PRIu64 "\n",
           subscript_rt_ctx_live_allocations(ctx));
    printf("host: clear_trap=%" PRId32 "\n",
           subscript_rt_ctx_clear_trap(ctx));
}

subscript_rt_ctx_enter_script(ctx);
subscript_export_readSlot(ctx, 1);
subscript_rt_ctx_exit_script(ctx);
```

```text
host: trap kind=1 pos_id=1 message=index 7 out of bounds for array length 3
host: live allocations=2
host: clear_trap=1
slot=20
```

That output pins three facts:

- Allocations, module state and the stdout sink are all intact after
  the trap. The host reads them.
- `subscript_rt_ctx_clear_trap` returns 1 and the Context is callable
  again. **It clears reporting state and rolls nothing back**: a run
  that trapped mid-`update` leaves script data exactly as it was at the
  fault. It refuses (returns 0) while a script frame is live, which is
  one reason why the host brackets each entry with
  `subscript_rt_ctx_enter_script` / `_exit_script`
  (`specs/blocks/compiler.md` §18.1a, §18.2b). The other reason is the
  outermost exit: the requested collection and the report of a failed
  task that nobody awaits run there
  ([The outermost exit](#the-outermost-exit)).
- **If the host never clears, the next entry does nothing.** The trap
  flag stays set, and generated code returns immediately after every
  fault-capable call. The host keeps running while the script is
  silently dead. Test `trap_kind` after every entry.

**`pos_id` resolves through `program.alloc.h`.** That header declares
`subscript_alloc_positions`, and `pos_id` indexes it. The same tables
name the class of each live allocation.

**`pos_id` 0 means that no script site exists**
(`specs/blocks/compiler.md` §112). Index 0 of
`subscript_alloc_positions` is a reserved entry: an empty file name,
line 0, and column 0. The ids of script sites start at 1, so the host
indexes the table directly and needs no arithmetic. A host that shows
a position to a user reads an empty file name as "the runtime holds no
script site for this trap" and prints the kind and the message alone.

Measured against `trapdemo.ts`, whose module global is
`let bank: i32[] = [10, 20, 30];` at line 1 and whose faulting read is
at line 4:

```c
#include "program.alloc.h"

/* className scans subscript_alloc_classes for class_id; omitted here. */
static void visit(void* userdata, uint32_t class_id, uint32_t pos_id, uint64_t bytes) {
    const subscript_alloc_position_info* p =
        pos_id < subscript_alloc_position_count ? &subscript_alloc_positions[pos_id] : NULL;
    if (p == NULL) {
        printf("live: class=%s bytes=%" PRIu64 " site=unknown id %" PRIu32 "\n",
               className(class_id), bytes, pos_id);
    } else if (p->file[0] == '\0') {
        /* The reserved entry: no script site exists for this record. */
        printf("live: class=%s bytes=%" PRIu64 " site=none\n",
               className(class_id), bytes);
    } else {
        printf("live: class=%s bytes=%" PRIu64 " site=%s:%" PRIu32 ":%" PRIu32 "\n",
               className(class_id), bytes, p->file, p->line, p->column);
    }
}
```

```text
positions=9 classes=8
live: class=Array bytes=48 site=trapdemo.ts:1:19
live: class=ArrayData bytes=16 site=trapdemo.ts:1:20
trap: kind=1 pos_id=1 site=trapdemo.ts:4:17
```

The count is 9 for eight script sites, because the reserved entry is
one of the nine.

A host has three coherent answers to a trap, in increasing cost:
accept the damaged state and continue; detach the failing subsystem,
which is what the trap observer's frame-current context is for; or
release the Context and rebuild from `subscript_init`. Only the third
restores consistency. The capstone
([`examples/host/main.c`](../examples/host/main.c)) detaches.

For streaming `print` output instead of draining a sink, register a
print observer (`subscript_rt_ctx_set_print_observer`, §18.2f). Neither
observer receives a Context pointer, and neither must call any
`subscript_rt_*` function taking that Context — that is an aliasing
violation, not a style rule.

### Step 7 — expose your engine to scripts

Handles and scalars cross as export parameters (Step 5). Everything
else — your structs, your arrays, your callbacks — crosses through your
own C API: the host presents a C header, and the mirror generator
produces the ambient declarations scripts compile against.

```sh
subscript bind --header engine.h -o engine.generated.d.ts
```

Verified on the repository's own facade: the command regenerates
[`examples/engine/engine.generated.d.ts`](../examples/engine/engine.generated.d.ts)
byte-identically from
[`examples/engine/engine.h`](../examples/engine/engine.h). This C —

```c
typedef struct EngineWorld_T *EngineWorld;

typedef struct EngineTransform {
    bool engineInheritScale;
    float engineX;
    float engineY;
    float engineRotation;
    uint16_t engineLayer;
} EngineTransform;

void engineWorldSetName(EngineWorld engineWorld, EngineStringView engineName);
void engineWorldSetTransform(EngineWorld engineWorld, uint32_t engineEntityId,
                             EngineTransform engineTransform);
size_t engineWorldReadEntities(EngineWorld engineWorld, EngineEntityStateOut engineStates);
```

— becomes this mirror:

```ts
// excerpt of examples/engine/engine.generated.d.ts
// @subscript-c-header include="engine.h"
interface EngineWorld {
  readonly __sub_handle_EngineWorld: never;
}

declare class EngineTransform {
  engineInheritScale: boolean;
  engineX: f32;
  engineY: f32;
  engineRotation: f32;
  engineLayer: u16;
  constructor(engineInheritScale: boolean, engineX: f32, engineY: f32, engineRotation: f32, engineLayer: u16);
}

declare function engineWorldSetName(engineWorld: EngineWorld, engineName: string): void;
declare function engineWorldSetTransform(engineWorld: EngineWorld, engineEntityId: u32, engineTransform: EngineTransform): void;
declare function engineWorldReadEntities(engineWorld: EngineWorld, engineStates: EngineEntityState[]): u64;
```

An opaque handle is a branded interface. A length-carrying string view
is `string`. A (pointer, count) descriptor is `T[]`. A struct is your
struct, at your offsets: layout identity is asserted by `offsetof`
tests against the platform C compiler, not claimed.

A C function that completes later takes a `subscript_rt_completion` as
its last parameter and returns `void`. Name it with `subscript bind
--completion <function>=<result>`. The mirror then declares it without
the endpoint parameter, with the result `Promise<T>`, and the script
awaits it. The host completes the operation later with
`subscript_rt_complete_value`, `subscript_rt_complete_void`, or
`subscript_rt_complete_error` (§178). For `string` and `u8[]` results, use
`subscript_rt_complete_string` and `subscript_rt_complete_bytes` (§184).
These functions copy the host buffer into a Context-owned value.
`INVALID_UTF8` (5) rejects invalid text, including an Error message.
`TOO_LARGE` (6) rejects a byte length above `i32::MAX`.
Both statuses leave the source pending so that the host can retry.

The frontend is libclang, so it parses real C — preprocessor,
attributes, typedefs, nested structs, function-pointer typedefs, enums,
flag typedefs. A construct it cannot map to a boundary type fails loud
and names the construct; no invalid mirror is written. The output is
generated code: regenerate it, never hand-edit it (this repository's
gate rejects drift between `engine.h` and its committed mirror).

Pass the mirror to every subcommand that reads the program:

```sh
subscript check  game.ts --mirror engine.generated.d.ts
subscript emit   game.ts --mirror engine.generated.d.ts --no-entry -o gen/
subscript build  --source game.ts --mirror engine.generated.d.ts \
                 --host engine.c --host main.c -o out --run
```

`subscript run` takes no `--mirror` and rejects the flag with exit 2. A
program that binds a header is built and run through `build`.

The declarations set the cost of each foreign call, and the call site
does not show it. To see it, run `subscript boundary` with the
arguments of `check`. The command prints one line for each call site
and each crossing position. A line gives the pass: the value, the
script memory, or a scratch copy that the call builds. In brackets, it
names the members that make the struct a scratch copy. After
`writes-back`, it names the members that the call copies back when C
changed them (`compiler.md` §189). A replaced pair receives a copy of the C
elements. A replaced non-null pointer gives an error (§325).

```sh
subscript boundary game.ts --mirror engine.generated.d.ts
```

```text
// excerpt of cli/tests/boundary/a100-interop-texture-descriptor-read.txt
corpus/accept/a100-interop-texture-descriptor-read.ts:26:3 subProbeTextureDescriptorFill descriptor: scratch written-back if changed, none for null [SGPUProbeTextureDescriptor.label string view, SGPUProbeTextureDescriptor.viewFormats pair] writes-back label extent viewFormats format mipLevelCount sampleCount dimension usage
corpus/accept/a100-interop-texture-descriptor-read.ts:26:3 subProbeTextureDescriptorFill descriptor.label: string view of script bytes
corpus/accept/a100-interop-texture-descriptor-read.ts:26:3 subProbeTextureDescriptorFill descriptor.viewFormats[]: script memory
```

See the walkthroughs
[`e09-c-structs-and-slices.ts`](../examples/e09-c-structs-and-slices.ts)
and
[`e10-c-callbacks-and-handles.ts`](../examples/e10-c-callbacks-and-handles.ts),
and the capstone [`examples/host/game.ts`](../examples/host/game.ts)
for the whole pattern in use.

#### How long a host object stays valid

A handle follows the same rules by every route that brings it to the
script (`compiler.md` §142): an entry parameter, a foreign-call result,
or a field or element of a struct that your C API returns or fills.

1. The handle transfers no ownership. The script can copy it, keep it
   in any object, closure, or module global, and use it later.
2. You keep the object valid while any script code of that Context can
   use the handle. A script object that holds the handle keeps nothing
   alive on your side. The runtime does not detect a use after you
   destroy the object.
3. The simplest policy is the Context-scoped lifetime. Keep the object
   until the Context and all its script activity, pending async work
   included, have ended. Destroy it after `subscript_rt_ctx_release`.

To destroy an object earlier, select one protocol and own it:

| Pattern | Your obligation |
|---|---|
| Explicit detach | Tell the script to drop every copy, then destroy the object after that point. |
| Reference counting | Give the script explicit retain and release calls. A handle copy does not retain. |
| ID with a generation | Pass an ID. Validate it at each call, and reject a stale generation. |

[`specs/blocks/examples.md`](../specs/blocks/examples.md) §5b gives
where each pattern fits. A `string` that the script passes to you is a
view, valid only during the call; copy it to keep it (§28, and
[the borrow rule](#a-pointer-that-the-host-borrows)). The
[TypeScript tutorial](tutorial-typescript.md#values-that-come-from-the-host)
gives the script's view of each value that comes from the host.

#### Round-tripping script objects through the host

A host can hold references to script-side objects and hand them back
into script code as arguments — through one decided mechanism, the
registered callback with two userdata slots
([`e10-c-callbacks-and-handles.ts`](../examples/e10-c-callbacks-and-handles.ts)):

```ts
class EventLog { hits: i32 = 0; }
const log: EventLog = new EventLog();     // script-side reference class
const sink: EngineEventSink = new EngineEventSink(
  (message, userdata1, userdata2) => {    // non-capturing (C5)
    if (userdata1 != null) {
      const eventLog = userdata1 as EventLog;  // checked nominal cast
      eventLog.hits = eventLog.hits + 1;
    }
  },
  log,     // crosses to C as an opaque void*
  null,
);
```

On the C side there is nothing runtime-specific to call: the script's
lambda arrives as an ordinary function pointer, the objects as `void*`,
and firing is a plain C call. From
[`examples/engine/engine.c`](../examples/engine/engine.c), with the
null guards and the local copies removed:

```c
/* Registration, called by the script: store, do not fire. */
void engineWorldSetEventSink(EngineWorld engineWorld, EngineEventSink engineSink) {
    struct EngineWorld_T *engineCheckedWorld = engineWorldChecked(engineWorld);
    engineCheckedWorld->engineEventSink.engineCallback = engineSink.engineCallback;
    engineCheckedWorld->engineEventSink.engineUserdata1 = engineSink.engineUserdata1;
    engineCheckedWorld->engineEventSink.engineUserdata2 = engineSink.engineUserdata2;
    engineCheckedWorld->enginePendingEvent = ENGINE_EVENT_WORLD_READY;
    engineCheckedWorld->engineEventPending = engineSink.engineCallback != NULL;
}

/* Later, on the Context's thread — the capstone pumps once per frame,
 * after the update entry returns (examples/host/main.c). */
void engineWorldPump(EngineWorld engineWorld) {
    struct EngineWorld_T *engineCheckedWorld = engineWorldChecked(engineWorld);
    EngineStringView engineMessage;
    engineMessage.engineData = engineCheckedWorld->engineName;
    engineMessage.engineLen = engineCheckedWorld->engineNameLength;
    engineCheckedWorld->engineLastEvent = engineCheckedWorld->enginePendingEvent;
    engineCheckedWorld->engineEventPending = false;    /* clear before the fire */
    engineCheckedWorld->engineEventSink.engineCallback(  /* fires the script lambda */
        engineMessage,
        engineCheckedWorld->engineEventSink.engineUserdata1,  /* the script objects */
        engineCheckedWorld->engineEventSink.engineUserdata2);
}
```

The real `engineWorldPump` copies the callback and both slots into
locals before it fires, so a callback that re-registers does not change
the call in flight.

The pointers come back to the script typed `object | null`; the script
narrows and casts to the concrete class. Registration itself never
fires (`e10` prints `deferred=0,0` before the pump and `ready=1,…`
after), and the capstone fires from its frame loop as a plain call —
outside the `enter`/`exit` bracket that wraps exported entries. Three
rules govern the round trip:

- **Registered userdata survives collection.** `Context.collect` roots
  every live binding's userdata slots, so an object handed to the host
  is never swept while its registration lives — it is released only by
  explicit `Context.free` or by releasing the Context
  (`specs/blocks/compiler.md` §14.4b). One consequence to plan for:
  replacing a registration does not release the old userdata —
  bindings live for the whole Context — so long-lived hosts free
  superseded userdata explicitly. The intended shape is a long-lived
  userdata object re-registered as-is (identical registrations intern
  to one record and cost nothing); registering *freshly allocated*
  userdata repeatedly grows a record per registration, and both halves
  of that mistake are caught — the compiler warns on the loop-visible
  form (`W003`), and a host-set threshold
  (`subscript_rt_ctx_set_binding_count_advisory`) reports real binding
  growth through the diagnostics observer for the per-frame form only
  the host's loop can produce. A request needs fresh userdata each
  time, and the section "One-shot requests" below is the form for it.
- **Explicit `Context.free` of registered userdata is the remaining
  hazard, and it is caught twice.** At fire time, the trampoline
  refuses to enter script with dead userdata — a
  `callback-userdata-freed` trap, exact while freed-handle diagnostics
  retain the record and best-effort otherwise. At free time, an
  optional observer (`subscript_rt_ctx_set_diagnostics_observer`)
  reports the release of still-registered userdata the moment it
  happens; unset, the check costs nothing.
- **Fire on the Context's thread**, like every other entry (§14.6).
- **Userdata is opaque to C.** Script-only classes do not appear in
  your header; data the host must read belongs in mirrored boundary
  types instead.

The callback is how the host reaches script code that is *not* an
export — a lambda the script registered. An export is the other
direction, and it now carries parameters (Step 5).

#### One-shot requests: a registration that the host ends

The rules above fit a listener that lives as long as the Context. They
do not fit a request. A callback does not capture (C5), so the state
of one request travels in userdata. A host that starts N requests
therefore registers N distinct userdata objects, and each one stays
rooted until the Context ends.

For that shape, select the explicit lifetime for the callback-info
struct when you generate the mirror (`specs/blocks/compiler.md` §111).
The example engine carries one such struct, `EngineRequestInfo`, so its
mirror is generated with the selection:

```sh
subscript bind --header examples/engine/engine.h \
    --explicit-callback-lifetime EngineRequestInfo \
    -o examples/engine/engine.generated.d.ts
```

The option can repeat. The script does not change: it fills the same
struct and passes it to your function. Each crossing of a selected
struct now creates one registration, and the host ends it:

```c
/* Read the Context of a registration. Call it at the crossing, or
 * inside a fire. */
subscript_rt_context* subscript_rt_cb_registration_context(void* registration);

/* End a registration. Returns 1 for an open registration of ctx.
 * Returns 0 for every other pointer, and changes nothing. */
int32_t subscript_rt_ctx_callback_release(subscript_rt_context* ctx, void* registration);
```

Your function receives the registration where it receives a binding
today: in the first userdata field. The callback field holds the
function pointer to fire, and you pass both back unchanged. The example
engine is a working adapter of this shape. It holds a small table of
pending requests, and one helper carries every release, so the count it
reports is the number of registrations it ended
([`examples/engine/engine.c`](../examples/engine/engine.c)):

```c
// excerpt of examples/engine/engine.c
static void engineRequestRelease(
    struct EngineWorld_T *engineWorld,
    subscript_rt_context *engineContext,
    void *engineRegistration) {
    if (engineContext == NULL || engineRegistration == NULL) {
        return;
    }
    if (subscript_rt_ctx_callback_release(engineContext, engineRegistration) != 1) {
        return;
    }
    if (engineWorld != NULL) {
        engineWorld->engineReleaseCount += 1;
    }
}

int32_t engineRequestStart(
    EngineWorld engineWorld,
    bool engineImmediate,
    EngineRequestInfo engineInfo) {
    struct EngineWorld_T *engineCheckedWorld = engineWorldChecked(engineWorld);
    /* 111 rule 5a: a function the script calls receives no Context. The
     * registration answers, and it is certainly live at this crossing. */
    subscript_rt_context *engineContext =
        subscript_rt_cb_registration_context(engineInfo.engineUserdata1);
    EngineRequestSlot *engineSlot;
    int32_t engineNumber;

    if (engineContext != NULL) {
        engineCheckedWorld->engineRequestContext = engineContext;
    }
    engineSlot = engineRequestFreeSlot(engineCheckedWorld);
    if (engineSlot == NULL) {
        engineRequestRelease(
            engineCheckedWorld,
            engineCheckedWorld->engineRequestContext,
            engineInfo.engineUserdata1);
        return ENGINE_REQUEST_REFUSED;
    }
    engineSlot->engineCallback = engineInfo.engineCallback;
    engineSlot->engineRegistration = engineInfo.engineUserdata1;
    engineSlot->enginePending = true;
    engineCheckedWorld->engineRequestNumber += 1;
    engineNumber = engineCheckedWorld->engineRequestNumber;
    if (engineImmediate) {
        /* The start completes before it returns, through the release
         * path the pump uses (111.2 one-shot). */
        engineRequestComplete(engineCheckedWorld, engineSlot);
    }
    return engineNumber;
}
```

The completion is the other crossing. It fires one time and then ends
the registration, because that is the point where no later call can
occur. The immediate start above reaches it too, so one path serves
both:

```c
// excerpt of examples/engine/engine.c
static void engineRequestComplete(
    struct EngineWorld_T *engineWorld,
    EngineRequestSlot *engineSlot) {
    EngineEventCallback engineCallback = engineSlot->engineCallback;
    void *engineRegistration = engineSlot->engineRegistration;
    EngineStringView engineMessage;
    engineMessage.engineData = engineWorld->engineName;
    engineMessage.engineLen = engineWorld->engineNameLength;
    engineSlot->enginePending = false;
    if (engineCallback != NULL) {
        /* 111 rule 4: the registration goes back in the first userdata
         * slot, and the second slot carries the null the marshaling
         * wrote. */
        engineCallback(engineMessage, engineRegistration, NULL);
    }
    engineSlot->engineCallback = NULL;
    engineSlot->engineRegistration = NULL;
    engineRequestRelease(
        engineWorld,
        engineWorld->engineRequestContext,
        engineRegistration);
}
```

The script side is one non-capturing lambda and one state class. Nothing
in the program keeps a reference to that state: the registration holds
it until the host ends it, and a completion can start the next request
while its own call runs
([`examples/e12-one-shot-requests.ts`](../examples/e12-one-shot-requests.ts)):

```ts
// excerpt of examples/e12-one-shot-requests.ts
class Request {
  world: EngineWorld;
  name: string;
  follows: i32;
  steps: i32[];

function startRequest(
  world: EngineWorld,
  request: Request,
  immediate: boolean,
): i32 {
  const info: EngineRequestInfo = new EngineRequestInfo(
    (message, userdata1, userdata2) => {
      if (userdata1 != null) {
        const state = userdata1 as Request;
        print(`done ${state.name} ${state.steps.length + message.length}`);
        if (state.follows > 0) {
          startRequest(
            state.world,
            new Request(state.world, `${state.name}-next`, state.follows - 1),
            false,
          );
        }
      }
    },
    request,
    null,
  );
  return engineRequestStart(world, immediate, info);
```

That program starts one request that completes inside the start call and
two that complete at a pump, starts a fourth that the engine refuses,
prints the count the engine reports after each step, and asks for a
collection at the end. Its committed output on both tiers:

```text
// excerpt of examples/e12-one-shot-requests.expected
done alpha 4101
released 1
released 1
refused -1
released 2
done beta 4101
done gamma 4101
released 4
done gamma-next 4101
released 5
reclaimed 1
```

`refused -1` is the rule below at work. The refused start crossed the
boundary, so it created a registration; the engine ended it inside the
start call, and `released 2` reports that before any pump runs.

`reclaimed 1` is a comparison, not a byte count. The engine reads
`subscript_rt_ctx_live_bytes` through the Context it kept and answers
whether the live bytes fell by the 8,192 bytes the program named. The
byte counts differ by tier and by memory mode; the fall does not.

The release is a statement that you make: you start no more calls
through this registration. It cancels no native work and unregisters
nothing. Do those first. Five rules follow from that.

- **Release one time, when no later fire can occur.** For a one-shot,
  that is after the last callback returns. A start function that
  completes before it returns uses the same path. If a start fails
  after the crossing, the registration exists: release it.
- **A request to cancel is not the end.** For a subscription, ask the
  native side to remove it, wait until no queued notification can still
  fire, and release then. If the removal ends later, hold the
  registration until the native side confirms it.
- **A release from inside the callback is legal.** The runtime keeps
  the record and its userdata until the last active call returns.
- **A fire after the release is your defect, and the runtime reports
  it.** The fire enters no script code and records the trap
  `callback-registration-ended`. The trap is certain while a call still
  runs through that registration. After the registration ends it is
  best-effort: the runtime keeps no record of ended registrations, so
  do not rely on it after the address is used again. The same holds for
  a second release of an old pointer.
- **The release removes a root and nothing else.** It does not collect
  and it does not free the userdata. A script reference keeps the
  object. If nothing reaches it, the next collection reclaims it, so
  the memory of completed requests returns.

Stop every notification source and release every registration before
you destroy the Context. The destruction frees the records and runs no
callback. Read
[`e12-one-shot-requests.ts`](../examples/e12-one-shot-requests.ts) whole
for the teaching path. For a stricter adapter — a subscription with a
removal that ends at a later pump, a release from inside the callback,
and a fire after the release — read
[`a247-registration-one-shot-paths.ts`](../corpus/accept/a247-registration-one-shot-paths.ts)
and
[`a249-registration-chained-one-shots.ts`](../corpus/accept/a249-registration-chained-one-shots.ts)
against
[`corpus/interop/interop.c`](../corpus/interop/interop.c).

### Step 8 — a frame loop: exports beyond `main`

Every host-callable export becomes a C symbol
`subscript_export_<name>` — in both tiers, so the host code below is
identical whether the script runs under the dev JIT or as emitted C.
The generated `program.h` owns all host entry declarations. Include it
instead of declaring entries by hand. For a zero-argument export, the shared function-pointer type
`subscript_main_entry` names the signature:

```c
#include "program.h"
```

The capstone host wraps every call in the same bracket
([`examples/host/main.c`](../examples/host/main.c)):

```c
static bool hostCallScript(
    subscript_rt_context *ctx,
    subscript_main_entry entry) {
    subscript_rt_ctx_enter_script(ctx);
    entry(ctx);
    subscript_rt_ctx_exit_script(ctx);
    return subscript_rt_ctx_trap_kind(ctx) == 0u;
}
```

Five facts describe the protocol:

- **`enter`/`exit` bracket each entry.** They maintain the runtime's
  script-depth, so trap clearing and the observers behave correctly
  (`specs/blocks/compiler.md` §18.1a). The exit that takes the depth to
  0 is the outermost exit, where the requested collection and the
  failed-task report run (§342 rule 8a;
  [The outermost exit](#the-outermost-exit)).
- **The return channel is the trap state, nothing else.** Entries
  return `void`; after each call the host asks
  `subscript_rt_ctx_trap_kind` (0 = no fault).
- **Data crosses as parameters, or through your facade.** A boundary
  scalar, a handle, or a wire-mapped alias goes in the call itself
  (Step 5). Anything wider — a struct, an array, a string — goes
  through your own C API, which the script reads and writes on both
  sides of the entry. `game.ts`'s `update` starts by reading
  `engineFrameWorld()`, `engineFrameFixedStep()` and
  `engineFrameIndex()`, because that host stages its frame state. A
  host that pushes the same values instead declares
  `export function update(world: EngineWorld, dt: f32): void` and
  passes them. Both shapes are measured, and both work.
- **Script state persists between calls.** Module-level variables live
  in the Context: `game.ts`'s `session`, created in `init`, is read and
  updated by every following `update`. The state's lifetime is the
  Context's, and it ends at `subscript_rt_ctx_release`.
- **One host entry at a time.** A host entry is `subscript_init`, each
  `subscript_export_<name>`, `subscript_rt_ctx_async_step`, and
  `subscript_rt_ctx_async_step_budget`. Do not call a host entry from a
  foreign function, or from a callback that C calls during a foreign
  call. That call runs no script code. It sets the trap kind
  `SUBSCRIPT_RT_TRAP_HOST_ENTRY_REENTRY`, and the outer entry stops with
  that trap when the foreign call returns (`specs/blocks/compiler.md`
  §223). A callback that the script registered stays legal during a
  foreign call.
  If the host calls a stored callback outside a host entry, that
  callback is a host entry for its run (§224). A host entry that C
  calls during the callback traps, and the callback stops. No outer
  entry exists, so the trap stays on the Context. Read it with
  `subscript_rt_ctx_trap_kind` after the callback returns.

So a frame loop is: stage or gather the frame's inputs →
`hostCallScript(ctx, subscript_export_update)` (or a direct call with
parameters) → read outputs and drain `print` text — once per frame,
with `init` before the first frame and `shutdown` after the last,
exactly as `main.c` does. The capstone also calls
`subscript_rt_ctx_collect(ctx)` once per frame, after the entry and the
pump return, outside the bracket (see the memory model above). This
collects at a frame boundary that the host selects. The script writes
no release code for its per-frame garbage. The capstone's measured run:

```text
host:init index=1
script:init step=0.25
host:state entities=1 flags=3 layer=1
host:frame=0 index=2
script:update x=0.25,step=0.25
host:frame=0 allocations-before=8 allocations-after=2
host:state entities=1 flags=3 layer=2
host:frame=1 index=3
script:update x=0.5,step=0.25
host:frame=1 allocations-before=5 allocations-after=2
...
script:shutdown
```

The `allocations` lines show the collection from outside. A frame
allocates much less than the 16 MiB minimum headroom, so no automatic
collection runs in it. Each frame leaves its garbage live until the
host collects, and the collection returns the count to 2. Without the
host collection, the same run counts 8, 11, and 14 live allocations
after frames 0, 1, and 2, until the allocated bytes make a collection
due.

### Step 9 — workers, and which thread drives which Context

A **Context is single-threaded**. Every `subscript_rt_*` call and every
export invocation on one Context must come from one thread at a time —
the header calls this the exclusive Context contract
(`specs/blocks/compiler.md` §14.6). That statement is per Context, and
it is not a statement that the language is single-threaded.

Scripts spawn threads. `Worker.spawn(entry)` starts a runtime-owned OS
thread with a **fresh Context of the same program image**, and messages
cross as copies (`specs/blocks/compiler.md` §38–§40, §84;
`specs/blocks/stdlib.md` §16). A worker script looks like this:

```ts
class Job {
  start: i32;
  end: i32;
  constructor(start: i32, end: i32) {
    this.start = start;
    this.end = end;
  }
}

class Total {
  sum: i32;
  constructor(sum: i32) {
    this.sum = sum;
  }
}

function accumulate(inbox: Inbox<Job>, outbox: Outbox<Total>): void {
  const job: Job | null = inbox.wait();   // blocks on the worker's own thread
  if (job == null) {
    return;                               // the parent closed the inbox
  }
  let sum: i32 = 0;
  let value: i32 = job.start;
  while (value < job.end) {
    sum += value;
    value += 1;
  }
  outbox.post(new Total(sum));            // the payload crosses as a byte copy
}

export function main(): void {
  const a: Worker<Job, Total> = Worker.spawn(accumulate);
  const b: Worker<Job, Total> = Worker.spawn(accumulate);
  a.post(new Job(0, 1000));
  b.post(new Job(1000, 2000));
  a.close();
  b.close();
  a.join();                               // traps (kind 22) if the worker trapped
  b.join();
  const first: Total | null = a.poll();   // never blocks
  const second: Total | null = b.poll();
  if (first != null && second != null) {
    print(`a=${first.sum} b=${second.sum} total=${first.sum + second.sum}`);
  }
}
```

What the host must know:

- **The host never touches a worker Context.** The runtime creates it
  on the worker thread, runs the module initializer there, runs the
  entry, and releases it there. Thread affinity holds by construction.
- **A worker Context takes the collection mode of its parent.** At the
  spawn it gets the mode and the minimum headroom of the parent
  Context (§342 rule 18). It collects on its own thread.
- **Your thread still owns your Context.** Nothing in the worker model
  lets a second thread call `subscript_rt_*` on the Context the host
  drives.
- **Worker handles never outlive the parent Context.** Releasing the
  parent closes, joins, and frees every live worker
  (`subscript_rt_worker_spawn` in the generated header).
- **A worker failure is loud at `join` and at `receive`**, as trap
  kind 22 (`worker-trapped`) on the joining or receiving Context. It is
  never silent.
- **A worker's `print` goes to the worker's own sink, not to yours.**
  That sink dies with the worker Context. Measured on both tiers: a
  worker that prints produces no line in the parent's output and none
  through the parent's print observer.
- **Messages are copies, including `string` fields** (§84). The
  receiving Context materializes a fresh object and a fresh string per
  slot. A mutation after `post` is not visible on the other side.

Measured, same program, both tiers:

```text
$ subscript run worker.ts
a=499500 b=1499500 total=1999000

$ subscript build --source worker.ts --host workerhost.c -o out --run
host-observer: a=499500 b=1499500 total=1999000
host: trap_kind=0
```

`Worker`, `Inbox` and `Outbox` values are Context-affine: the checker
rejects them as module globals, class fields, array elements, container
type arguments, and lambda captures. That is what keeps a live worker
handle from reaching another Context.
[`examples/e11-parallel-workers.ts`](../examples/e11-parallel-workers.ts)
is the worked example: four workers, four Contexts, one aggregated
result.

`receive()` is the form that composes with `await`. It returns a
`Promise<Out | null>` that completes with the oldest message of the
outbox, or with `null` after the worker ended and its outbox is empty.
If no message is available, the receive waits, and it completes at a
scheduler step of your Context, never on the worker thread. While a
receive waits, `poll()` returns `null`.

```ts
class Num {
  value: i32;
  constructor(value: i32) {
    this.value = value;
  }
}

function twice(inbox: Inbox<Num>, outbox: Outbox<Num>): void {
  const n: Num | null = inbox.wait();
  if (n != null) {
    outbox.post(new Num(n.value * 2));
  }
}

export async function main(): Promise<void> {
  const worker: Worker<Num, Num> = Worker.spawn(twice);
  worker.post(new Num(21));
  worker.close();
  const reply: Num | null = await worker.receive(); // completes at a step
  const end: Num | null = await worker.receive(); // null: the worker ended
  print(reply != null ? `reply=${reply.value}` : "none");
  print(end == null ? "ended" : "more");
}
```

```text
reply=42
ended
```

A host that owns its loop calls `subscript_rt_ctx_async_step(ctx)`
while `subscript_rt_ctx_async_pending(ctx)` is not zero. A message for
a receive that waits makes that count not zero, so the frame loop needs
no other call. A program with no other work calls
`subscript_rt_ctx_async_wait(ctx)` when the count is zero. It blocks
until a receive can complete and returns 1, or returns 0 at once if no
receive waits. Then step again. The generated `entry.c` does this.

### The rules a host must know

Facts that shape a host design, collected in one place; each links its
contract.

- **Callbacks reach scripts only on your thread, only when you call.**
  A registered script callback fires on the thread that makes the C
  call, and never spontaneously from another thread — cross-thread
  delivery is a permanent non-goal (§14.6). If your engine completes
  work on a worker thread, hand the result to the thread that owns the
  Context, and deliver it there.
- **`Math.random` is deterministic; `Date.now` is not.**
  `Math.random()` starts from a fixed contract seed in every fresh
  Context, so two runs produce the same stream, and
  `subscript_rt_ctx_seed_random` reseeds it. `Date.now()` reads the
  system UTC clock by default (`specs/blocks/stdlib.md` §3);
  `subscript_rt_ctx_set_now` pins it. Measured on one program, two
  fresh Contexts in one process:

  ```text
  host: pass=0                       # defaults
  r0=0.7085450778517304
  now=1788833893419
  host: pass=1                       # seed_random(42), set_now(1700000000000)
  r0=0.8143051451229099
  now=1700000000000
  ```

  For a reproducible replay, set both.
- **A long-running host must stream `print`, not drain it.** The
  Context sink is cumulative and a C host cannot drain it, so a script
  that prints every frame grows it without bound. Register a print
  observer (`subscript_rt_ctx_set_print_observer`): each line reaches
  your callback and nothing is retained (§18.2f).
- **An entry that never returns is yours to contain.** Calls are
  synchronous. An entry carries no checkpoint, so an accidental endless
  loop freezes the calling thread, and isolation against it is yours to
  supply. The one bounded subsystem is regular expressions, through
  `subscript_rt_ctx_set_regex_budget`.
- **Async scripts complete only if you step them.** An exported `async`
  entry runs to its first `await` and parks; your frame loop calls
  `subscript_rt_ctx_async_step(ctx)` to append existing parked frames
  after ready jobs, then drain the ready queue (§94.1 rules 8 and 9).
  Jobs that join the ready queue during the drain run in that step.
  Frames that park during the drain wait for the next step.
  `subscript_rt_ctx_async_pending(ctx)` counts ready jobs and parked frames
  (§94.2), and a `Worker.receive` that can complete (§349 rule 10). A host that never steps leaves them
  parked forever: no background scheduler runs. Releasing the Context drops parked computations without
  running any remainder. Measured:

  ```text
  script: warmup: start
  host: frame=0 pending=1
  script: step 1
  host: frame=1 pending=1
  script: step 2
  script: warmup: done after 2
  host: frame=2 pending=0
  ```

- **What you embed is the ship tier.** The runtime has no API for
  loading script source at run time: the emitted C is compiled into
  your binary like any other translation unit. The development tier
  (the JIT behind `subscript run` and `--watch`) serves the edit loop.
  A standing gate holds the two tiers and the committed goldens
  byte-identical on every corpus program (`specs/blocks/compiler.md`
  §8.3). A reference interpreter reads the same IR as a third witness
  over the entries that need no host C library (§85). That gate is
  what makes the split safe.

### Step 10 — the edit loop

`subscript check file.ts` type-checks without building (add
`--mirror engine.generated.d.ts` for programs that bind your header)
and renders errors with source context. A clean check says so:

```text
$ subscript check hello.ts
check: hello.ts: no errors
```

A rejection names the rule, and — where the construct is legal
TypeScript — shows both forms:

```text
$ subscript check bad.ts
error[S007]: bare `number` is rejected; there is no default numeric type — use a sized type (i8, u8, i16, u16, i32, u32, i64, u64, f16, f32, f64)
 --> bad.ts:2:16
  |
2 |   const value: number = 1;
  |                ^
  = rule: Bare `number` is rejected; sized numeric types are mandatory.
  = TypeScript accepts:
  |   const count: number = 3;
  = subscript:
  |   const count: i32 = 3;
  = why: `number` is a 64-bit float with no C width, so every declaration names one of the sized types. (collisions.md C3)
error: 1 error(s)
```

Exit codes are 0 (clean), 1 (program diagnostics), and 2 (usage or
environment). `--deny-warnings` turns the static warnings into a
failure for CI: `check` and `build` each exit 1 on the `W002` program
above, and each exits 0 without the flag. `run` executes that program,
and so executes its read after `Context.free`, which is undefined
(`collisions.md` Q6).

For iteration speed, `subscript run --watch file.ts` keeps a program
running while you edit it. A function-body edit is swapped into the
live session — module state survives, which the host relies on — while an
edit that changes a *declaration* (a class field, a signature) is
refused by name, and a broken edit renders its diagnostics while the
old program keeps running. A real session against
[`examples/hot-reload/`](../examples/hot-reload/) (`sh run.sh`, then
edit `demo.ts`). Each column holds one stream in its own captured
order; the rows show the sequence of edits, not a measured
interleaving:

```text
stdout                                       stderr
hot reload: run 1, editable result 10        watch: started
hot reload: run 2, editable result 77        watch: swapped          # body edit
                                             watch: refused: class DemoMarker
hot reload: run 3, editable result 77        watch: swapped          # class restored
hot reload: run 4, editable result 99        watch: swapped          # body edit
                                             error[S100]: type mismatch: the return value expects `i32`, got `string`
                                             watch: waiting for a fix
hot reload: run 5, editable result 55        watch: swapped          # fix
```

`run` counts up across every swap: the module state is the Context's,
and a body swap does not touch it. In-place swap needs the JIT, so
watch mode is dev-tier only — the standing gate is what makes iterating
there and shipping C safe.

`subscript run` covers programs without host C bindings. A program that
binds your header goes through `subscript build` (Step 7).

## Reading on

- [`examples/README.md`](../examples/README.md) — twelve single-concept
  examples with expected output, and the two C host programs.
- [`docs/generated/language-reference.md`](generated/language-reference.md)
  — every rejection rule with its pinned corpus entry.
- [`docs/generated/api-reference.md`](generated/api-reference.md)
  — the accepted standard-library surface, and the ES members the
  checker rejects.
- [`specs/blocks/compiler.md`](../specs/blocks/compiler.md) §18 — the
  host Context C API contract (observers, memory accounting,
  enter/exit); §59 and §61 — host-callable exports; §38–§40 and §84 —
  workers.
- [`runtime/include/subscript_runtime.h`](../runtime/include/subscript_runtime.h)
  — the generated header itself; every function is documented.

## The file provider

Enable `node:fs/promises` when you check or build the script.
Before `subscript_init`, copy your provider onto the Context:

```c
subscript_rt_file_provider provider = {
    sizeof(subscript_rt_file_provider), host_state, host_read, host_write
};
subscript_rt_ctx_set_file_provider(ctx, &provider);
```

The generated header declares `subscript_rt_file_read` and `subscript_rt_file_write` callback types.
Each callback receives the Context, userdata, UTF-8 path bytes and length, the result form, and a completion endpoint.
The write callback also receives the data bytes and length.
Form 0 is text. Form 1 is bytes.
Borrowed path and data bytes expire when the callback returns. Copy them before a deferred completion.
Complete each read with `subscript_rt_complete_string` or `subscript_rt_complete_bytes`.
Complete each write with `subscript_rt_complete_void`.
Use `subscript_rt_complete_error` for failures.
If a text completion returns `INVALID_UTF8` or `TOO_LARGE`, complete the still-pending source with an Error.
Call each completion on the Context owner thread. Stop delivery before Context destruction.
A null provider disables new requests. Existing requests keep their endpoints.
With no provider, a call completes with the catchable Error `missing file provider`.
A Worker Context has no provider: the provider runs on the Context owner thread, and a Worker runs on its own thread.
The entry that `subscript run` and `subscript build` generate installs no provider.
A host with its own `main` sets the provider before `subscript_init`.

For the Rust development tier, set `RunConfig.enabled_modules` and `RunConfig.file_provider` before `ReloadSession::new_configured`.
The session copies the provider before the module initializer runs.
