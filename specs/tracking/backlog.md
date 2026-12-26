# Backlog: open items in priority order

Status: triage at `2551f81a` (2026-11-17), updated by §324–§341 and from §362. The
Open lists of §342–§361 came in at `a1677fed` (2026-11-30), and
those of §371–§407 by 2026-12-06, and those of §408–§416 on
2026-12-25. It
comes from the Open lists of the contract sections, `specs/tracking/`, and `specs/blocks/collisions.md`.
The triage read the repository. It did not run the CLI, so re-measure
an item before a section starts it.

Rank follows invariant 6: an item ranks high only if a typical program
or a typical host header reaches it. The list leaves out each item that
the owner put on hold or rejected (see the end).

When a section closes an item, delete the item here in the
implementation commit of that section.

## 1. Wrong output, a stopped process, or a failed build on accepted code

No item is open in this group.

## 1a. Programs that the checker accepts and `tsc` rejects

No item is open in this group.

## 2. Forms that `tsc` accepts and subscript rejects (and the reverse)

57. A read that `tsc` accepts is rejected where a place has the
    null fact and a non-null fact together, in the forms that §402 does
    not name: a `?:` whose other arm is `null`, a store to an element of
    a union type, an argument of a generic call whose result type is
    not its type parameter (§402.5). Each errs toward rejection; the
    checker has no type `never`. Small each.
55. Forms of the null fact: a condition held in a binding
    (`const isNull = v === null; if (isNull) …`) gives no fact, and the
    read is accepted where `tsc` gives TS2339 (§403.5 item 1). The
    diagnostic of a copy in the branch has the class of a form that
    `tsc` accepts (§378.4). Small each.
59. An initializer of a global with no type annotation has no fact
    of the top-level flow: `gt = new A(); const v = gt.x;` is S011
    (§380.4), and `const v = gt !== null ? gt.x : 0;` after a null
    declaration is accepted where `tsc` gives TS2339 (§379.4).
    Realistic. A measurement round at `a418256f` (2026-12-03) built
    two prototypes: a second check in source order, and an early
    inference through the operand types with no narrowing. Each
    made the member reads agree with `tsc`. Each kept the early
    type of the global (`const p = gt;` stays `A | null`, `tsc` has
    `A`) and gave each diagnostic of an initializer two times (14
    tests fail). The form needs one final type for each consumer
    and one owner for the diagnostics and the deferred work of an
    initializer. Open design question: compute the top-level flow
    before the consumers of the type, or check each consumer again
    after a type changes. On hold for an owner decision. A static
    initializer has the same result in `tsc` (TS18047); it stays.
16. The capture forms that §371, §374, §376, and §387 do not have:
    a lambda that leaves, an async arrow, and a binding of a counted
    type with a write that can run after the lambda need a shared
    cell; large. A leaving lambda after the last call of a writer
    (§387.4); small to medium. The `matchAll`
    fusion waits for the result type of §103.5 item 1.
61. A getter read has no narrowing: a call or a copy of a getter
    of a nullable function type after a null test is S100 (§381.6
    item 1). `tsc` accepts. A getter can return another value on a
    second read; the rule for a repeated read is not decided. Small
    to medium.
13. A generic class instance read inside another generic body has the
    plain type, and a conditional join takes its first branch's type,
    so a null test of a narrowed interface result is S100 there
    (§335.5 items 1, 2). A measurement round at `62132a65`
    (2026-12-03) built two forms of the join of a class `K` and a
    type parameter `U`. Giving each order the view of `U` accepted a
    program that `tsc` rejects (a return of the join as `U`) and, for
    an instance `U = Q`, called `Q.m()` on a `K` object: each tier
    printed -1, and `node` 7. Rejecting each order rejected the
    accept entry `a485` and two cells of the generic matrix that
    `tsc` accepts. At the pin the reversed order is sound: an
    instance with another class is rejected. A sound form needs a
    join that keeps the class of each branch for the dispatch, and a
    class instance type with the type arguments of each use site.
    Large; it errs toward rejection today.
15. C24 rows with no decided lowering (§154.4 items 4–13): `x!`,
    `**`, labels, string `<`/`>`, `yield*`, type-parameter defaults,
    local class or enum, generic aliases, `typeof`, and others. Each
    needs a design decision.
18. `Promise.reject`, `Promise.any`, and `Promise.allSettled` stay
    rejected (§366.4). Each needs a form that the language does not
    have: a value that a handle throws, an aggregate error, a record
    with a status. Design.
53. A default value of a parameter that assigns another parameter
    has no effect, in each tier (§376.6 item 2). Contrived; a
    defect that the tiers share.

69. An optional parameter (§406, §412, §415, §416) has forms that
    `tsc` accepts and the checker rejects: a truth test of the
    parameter, `if (a)` and `a && a.x` (§416.5 item 2, C24);
    `a = undefined`, `name?: T | null`, and a parameter whose type
    is a type parameter (§416.5 item 3); an optional parameter of a
    lambda or of a function type (§406.5 item 2); for a value type,
    an optional parameter with no fact, or `undefined`, at a
    parameter with a default (§412.2), and `x ?? d` and `x ??= d`
    with the presence fact (§412.6 item 1). A message for an
    optional field names `T | null` for a value type (§406.5 item
    5).

70. A nullable string-literal alias `A | null` (§407) has positions
    that `tsc` accepts and the checker rejects: an array element, a
    type argument, a `Map` or `Set` member, an async or generator
    result, a field of a `@ValueType` class, a boundary position, a
    JSON field, and a `switch` with `case null` (§407.5 items 1 to 3).
    `find` on `A[]` has no result form. `Enum | null` stays S011
    (§407.5 item 4).

71. A nullable value class `V | null` (§409) has positions that
    `tsc` accepts and the checker rejects: a field `W | null` of a
    `@ValueType` class, and a field `V | null` in `JSON.stringify`
    and `JSON.parse<D>` (§409.7 items 1, 2).

## 3. Gate and test infrastructure

20. Platform runs not recorded: §298.4 item 1 (`cl`), §280.4 item 3
    (Windows), §226.4 items 1–3 (x86-64), §225.4 item 1, C4029 (§183),
    §360.6 item 4 (the compound literal under MSVC), §349.6 item 4,
    §365.5 item 2 (the width of a `long` constant on Linux and Windows),
    §352.4 item 6. The Linux full gate has no record after
    `525f516d`: §407 to §416 did not run on that host. The Windows
    gate has no record after `48ec01ea`.
32. The stress sweep failed one time with no record (§346.5 item 1).
    If it fails again, keep the log first.

## 4. Interop surface

No open item.

## 5. Measured cost

25. An adopting async return expands its epilogue at each exit (about
    138 lines of C per value exit; §236.4 item 3).
26. Extra retain and release pairs, 19–21 ns per call (§255.4 items
    1–3, §256.4 item 1, §314.4 item 1).
27. Checker cost 1.04–1.06 of the pin (§160.4 items 1, 2).
44. The check of the initializer order is about quadratic when each
    constant passes a new lambda with a parameter or an effect to a
    function value: `invoke((): i32 => kI-1 + 1)` takes 5.7 s for 1,000
    constants, and a callback with a parameter 11.5 s (the plain chain
    0.16 s). Each route reads each lambda that reaches the parameter
    (§405.5 item 1). A form: keep, for each parameter, the latest
    global that a reaching lambda reads, and compare each route with it;
    find the lambda only for a diagnostic. A chain of direct calls also
    grows faster above 1,000 constants (§405.5 item 2).
60. Each `if` copies the fact set one time. One method with 1,000
    live null facts and 1,000 tests takes 1.03 s, 2.8 times the
    time before §378 (§378.6 item 2). A fact set that the branches
    share removes it. Contrived size.
28. The a22 x86-64 ship ratio at 2.18; §323.4 item 1; §269.4 item 1;
    §169.4 item 9; §325.5 items 2, 4; §326.5 item 1 (code size grows
    with the length of a fixed array of rebuilt structs); §327.5 item 1.

## 5a. The collector and the memory surface

37. Pauses with no budget at the end of a cycle. Measured at
    `cba5670b` (2026-12-03; release build, arm64, median of three;
    a sweep step of 250,000 small slots is 0.18 ms):
    - dead large blocks (§357.5 item 2): 0.04 ms for 1,000, 0.38 ms
      for 10,000, 5.3 ms for 100,000 blocks of 4 KiB; 0.87 ms for
      10,000 blocks of 64 KiB. The release of each block is most of
      the time;
    - completed tasks with a holder (§356.5 item 4): 1.5 ms for
      10,000, 17.6 ms for 100,000;
    - an operation root (§356.5 item 5): 1.2 ms for 100,000
      elements, 12.8 ms for 1,000,000.
    A prototype released the large blocks in the sweep steps with an
    ordered table: the end pause for dead blocks went to 0.004 ms,
    and the longest pause and the cycle time grew (9.1 ms and
    16.7 ms for 100,000 blocks). Open design questions: the table
    of the large blocks (stable slots with a position), the unit of
    the quota (blocks or bytes), the fields of the record, and one
    budget or three for the three parts. On hold for an owner
    decision. Medium each.
72. The pauses of one host call have no limit. Measured at
    `9001b817` (`m5a-collector-measurements.md` part D; ship tier,
    3,000 calls of a frame function, 200,000 live objects, the
    default budget): one call has at most 13 pauses, and their sum
    is at most 4.2 to 4.4 ms. The largest single pause is 0.53 to
    0.62 ms. Half the budget gives 24 pauses and the same sum. The
    poll on a loop backedge starts the next step inside the same
    call. The collection record has no count of pauses. Open design
    question: a limit for one host call in the automatic level, or
    the host-timed level as the answer. Owner decision.
40. A program cannot release a string, a closure environment, or a
    regex value before a collection (§358.6 item 3). Measured at
    `9001b817` (part A): with no collection, one iteration keeps
    111.9 bytes for two template strings and their concatenation,
    16 bytes for an environment, and 48 bytes for a regex. In the
    manual level these bytes never return. Medium.
38. The conservative scan keeps an object alive if an integer equals
    its address (§342.5 item 1). Measured at `9001b817` (part B):
    1,000,000 holders with counters, random integers, and random
    `f64` values keep 0 of 1,000,000 dead objects, in each of 60
    runs. Holders whose high half equals the high half of the block
    addresses keep 233 to 244. An address in a scalar array, in a
    string, or an interior address keeps none. Exact reference
    layouts are large. Contrived.
39. A cycle of unfinished tasks is not reclaimed (§348.5 item 4).
    Measured at `9001b817` (part C): two methods that await each
    other keep 112 bytes and 3 allocations for each pair. The
    program has a deadlock. A task that waits on a host completion
    keeps 64 bytes, and they return when the host completes it
    (§348.5 item 6). Contrived.
41. Not measured or not selected: §353.6 item 2, §357.5 item 4,
    §355.5 item 4, §356.5 item 3 (a minor collection), §348.5 item
    1, §359.4 (an in-place `map`, a receiver from a runtime
    method), §359.6 item 2.

## 5b. Development tier only

The owner decided on 2026-11-30 that a correction of the development
tier alone ranks below groups 2 to 5a.

65. Development tier: a new instance of a generic class refuses the
    swap, because it adds a class (§393 rule 6). A signature edit of a
    generic declaration while no instance is in use is accepted; a
    later edit that uses the instance again is refused until a
    restart (§393.5 item 1).
36. The dev tier and the interpreter have no mark and no sweep in
    steps (§356.5 item 2, §357.5 item 1). Large.

## 6. Contrived or MINOR (about 110)

- Narrowing and flow: §155, §158, §163, §164, §315–§318, §330.5
  items 1–3, §331.5 item 1, §332.5
  items 1, 2, §333.5 item 1,
  §334.5 item 2.
- Inference and cycles: §149, §156, §290, §306, §308, §312.
- Async and counted values: §166–§172, §176, §295, §323.4 item 2, §329.5 items 1, 2.
- Interop and runtime: §179, §187.3 items 3, 5, 7, 9–12, §259, §261,
  §263, §265, §267, §270, §271, `s178-host-completion-measurement.md`,
  §324.4 items 1, 2, §325.5 items 1, 3, §326.5 items 3, 4,
  §328.5 items 1–4.
- Code hygiene: §174.4 items 1, 6, §166.4 item 3, §220.4 item 3,
  §321.4 item 2, callback arity in `cemit/collection.rs`;
  §360.6 items 1–3.
- Collection: §346.5 item 2 (owner decision 2026-11-30: the two
  meanings of `subscript_rt_ctx_live_bytes` stay), §348.5 items 2, 3, §349.6 items 1, 2, 5, §350.6 items
  2, 4, §351.4 items 1, 3, 5, 6, §352.4 items 2, 3, §353.6 items
  3–5, §356.5 items 8, 9, §358.6 items 1, 2.
- Capture (§371–§377): §371.6 item 1, §372.6 item 1, §373.4,
  §373.6 items 3–5, §374.4 (`Map.groupBy`, a lambda in
  parentheses, an assignment of a `for…of` variable, a store in a
  lambda called at once as a definite assignment, a fact of an
  argument), §374.6 items 5, 6, §375.6 item 2, §376.4 (a lambda in
  a staying lambda that assigns, a lambda in an argument of the
  call with the write), §376.6 item 1 (the second and the third
  form), §376.6 items 3–5, §377.5 item 2.
- The null fact and the top level (§378–§380): §378.4 (`??=`, an
  element, a copy with no type annotation, a callback in a lambda
  called at once), §378.6 items 3, 4, §379.6 item 1, §380.6 items
  1, 2.
- Getter calls: §381.6 items 2, 3, §381.4 (an optional call).
- Initializer order cost: §382.6 items 2, 4.
- Return of a place with the two facts: §383.6 items 2, 3.
- The null fact in a lambda: §384.6 items 1–3.
- A `const` lambda that its function calls: §387.6 items 2–4.
- A null store in a lambda called at once: §386.6 items 1, 3, 4.
- Handle arrays and the count verifier: §388.4, §389.4.
- A default lambda that captures `this`: §390.5 item 1.
- A trap that is set when a collection step completes: §392.5 item 1.
- Short-circuit operands: §394.5 item 1.
- A getter call through a constraint: §396.5 items 1–3.
- The null exit of a lambda called at once: §397.5 item 2.
- A cursor that `tsc` types as `null`: §398.5 items 1, 2.
- A null store in a `try` with a `finally`: §401.5 items 1, 2.
- A null test gives the null fact: §403.5 item 2.
- The receiver of a value class in a staying lambda: §385.6 items
  1–3, §385.4 (a constructor, an async method, a generator
  method).
- A nullable value class: §409.7 items 3, 4.
- An array extension: §410.5 items 1–4.
- A method lookup by class: §411.4 items 1, 2.
- An optional parameter passes its absence on: §412.6 items 2–6.
- The C type of a storage and of its pointer: §413.3 items 1–4.
- The environment classifier of the development tier: §414.3
  items 1–3.
- An optional parameter of a reference type: §415.5 items 4–6.
- An optional reference parameter as a `T | undefined` value:
  §416.5 items 1, 4–6.
- Modules: §354.4 items 1–4.
- Workers and Promise aggregates: §362.4, §362.6 item 1.
- Promise statics: §366.6 items 2–4.
- Numeric literal `const`: §367.6 items 1–4.
- Mirror constants: §364.6 items 2–8, §365.5 items 1–9, §368.6
  items 2–6.
- Tutorial: §323.4 item 4.
- Tests: §337.5 item 1, §338.5 items 1–5, §348.5 item 5, §349.6
  items 3, 6, §350.6 item 1, §351.4 item 4, §352.4 items 1, 4, 5, 7,
  §355.5 items 1, 2, §356.5 items 6, 7, §359.6 item 1, §361.5 items
  3–5.
- Diagnostics: §339.5 item 1, §157.4 item 1, §167.4 items 1, 3, the
  S009 async-arrow example, §149.4 item 2, §186.4 items 1, 5, §321.4
  item 1, §312.4 item 2, `text-module-measure.md` §9.7 item 1,
  §143.4 item 2, §153.4 item 2, §170.4 items 3, 4, §174.4 item 4,
  §291.4 item 1, §303.4 items 1, 3, §313.4 item 1, §324.4 item 3,
  §326.5 item 2. Owner decision 2026-11-30: these rank as MINOR.
  Two were measured at `07a5a6b1` (§321.4 item 1, §324.4 item 3),
  and each needs a rare form.
- Gate and runner: §340.5 items 1–4, §363.5 items 1–3.
- Front end: §341.5 items 1–5.

## 7. Process and tooling

29. No totality check of the `compiler.md` §0 index; nothing detects a
    superseded section; no gate reads `docs/`.
30. Context-size countermeasures 3, 4, 6, 7
    (`context-size-2026-09-12.md`) are undecided.

## Left out: owner hold or rejection

- A C cast from an embedded-header link to its extension reads wrong
  values (§187 rule 14, §187.3 item 13; owner hold 2026-11-18).
- Rare `tsc` forms on hold: §240.4 items 3, 7, §244.4 item 1, §245.4
  item 1, §233.4 item 3.
- Environment function value adapter forms B and C (form A chosen).
- Host async: `_Nullable` handle return, per-root wake (on a downstream
  request only).
- Host API review items 1, 3, 4 (until a host states the need).
- The memory safety study (stopped).
- Legacy string method renames.
- A `Context.free` at a wrong point (Q6, by design).
- The collection record has no size field (§353.6 item 1): the
  project keeps no compatibility with a former header.
- Decided or withdrawn: §252.4 item 1, §301, §289.4 items 1, 2,
  §236.4 item 2, §238.4 item 3, §154.4 item 1, §232.4 item 1, §212.4
  item 7, §215.4 item 4, §221.4 item 5, §103.5 item 1, collisions.md
  §3.
