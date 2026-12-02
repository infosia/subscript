# Backlog: open items in priority order

Status: triage at `2551f81a` (2026-11-17), updated by §324–§341 and from §362. The
Open lists of §342–§361 came in at `a1677fed` (2026-11-30). It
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

## 2. Forms that `tsc` accepts and subscript rejects (and the reverse)

13. A generic class instance read inside another generic body has the
    plain type, and a conditional join takes its first branch's type,
    so a null test of a narrowed interface result is S100 there
    (§335.5 items 1, 2). A class instance type would need the type
    arguments of each use site. Medium to large.
15. C24 rows with no decided lowering (§154.4 items 4–13): `x!`,
    `**`, labels, string `<`/`>`, `yield*`, type-parameter defaults,
    local class or enum, generic aliases, `typeof`, and others. Each
    needs a design decision.
16. The capture forms that §371 and §374 do not have: a lambda in a
    `const` that its function calls (it needs a check of where the
    value goes), medium; a shared cell for an async arrow, a lambda
    that leaves, and a binding of a counted type, large; the
    `matchAll` fusion, which waits for the result type of §103.5
    item 1.
53. A default value of a parameter that assigns another parameter
    has no effect, in each tier (§376.6 item 2). Contrived; a
    defect that the tiers share.
55. The null fact in the forms that §379.4 and §378.4 list: an
    initializer of a global with no type annotation, a lambda that
    reads a place with the fact, and the class of the diagnostic
    for a copy in the branch. `tsc` rejects the first two; small.
56. A non-null fact does not go from one top-level statement to the
    next (§379.4). `tsc` accepts; small.
47. No check reports a fresh call result with no holder at a
    raise edge (§373.6 item 1). The walk needs two more facts.
    Medium.
48. A handle array that a function returns, and an array literal
    of handles, are S013 where the program does not await them; a
    local array is accepted (§373.6 item 2). `tsc` accepts each.
46. A default lambda that captures `this` (§371.6 item 3), and a
    call of a getter that returns a function value (§371.6 item
    4). `tsc` accepts each.
18. `Promise.reject`, `Promise.any`, and `Promise.allSettled` stay
    rejected (§366.4). Each needs a form that the language does not
    have: a value that a handle throws, an aggregate error, a record
    with a status. Design.

## 3. Gate and test infrastructure

20. Platform runs not recorded: §298.4 item 1 (`cl`), §280.4 item 3
    (Windows), §226.4 items 1–3 (x86-64), §225.4 item 1, C4029 (§183),
    §360.6 item 4 (the compound literal under MSVC), §349.6 item 4,
    §365.5 item 2 (the width of a `long` constant on Linux and Windows),
    §352.4 item 6.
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
44. The check of a chain of module constants is quadratic in its
    length: 1,000 constants take 4.7 s to 11.7 s (§370.6 item 3).
28. The a22 x86-64 ship ratio at 2.18; §323.4 item 1; §269.4 item 1;
    §169.4 item 9; §325.5 items 2, 4; §326.5 item 1 (code size grows
    with the length of a fixed array of rebuilt structs); §327.5 item 1.

## 5a. The collector and the memory surface

37. Pauses with no budget: the large blocks at the end of a sweep
    (§357.5 item 2), the marks of §348 inside the end (§356.5 item
    4), and an operation root of the size of the data (§356.5 item
    5). Medium each.
38. The conservative scan keeps an object alive if an integer equals
    its address (§342.5 item 1). Exact reference layouts are large.
39. A cycle of unfinished tasks is not reclaimed (§348.5 item 4).
40. A program cannot release a string, a closure environment, or a
    regex value before a collection (§358.6 item 3). Medium.
41. Not measured or not selected: §353.6 item 2, §357.5 items 3, 4,
    §355.5 item 4, §356.5 item 3 (a minor collection), §348.5 items
    1, 6, §359.4 (an in-place `map`, a receiver from a runtime
    method), §359.6 item 2.

## 5b. Development tier only

The owner decided on 2026-11-30 that a correction of the development
tier alone ranks below groups 2 to 5a.

17. Development tier: the first use of a new generic instance refuses
    the hot-reload swap (§119.4 item 2). Medium.
34. `ReloadSession` has no function that sets the collection mode or
    the step budget (§356.5 item 10). A host in a development session
    cannot select the host-timed level. Small to medium.
43. An edit that adds the first `Promise.resolve` of a value type
    refuses the hot-reload swap (§366.6 item 1). Small to medium.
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
