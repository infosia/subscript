# Backlog: open items in priority order

Status: triage at `2551f81a` (2026-11-17), updated by §324–§341 and from §362. The
Open lists of §342–§361 came in at `a1677fed` (2026-11-30), and
those of §371–§407 by 2026-12-06, and those of §408–§417 by
2026-12-26. It
comes from the Open lists of the contract sections, `specs/tracking/`, and `specs/blocks/collisions.md`.
The triage read the repository. It did not run the CLI, so re-measure
an item before a section starts it.

Rank follows invariant 6: an item ranks high only if a typical program
or a typical host header reaches it. The list leaves out each item that
the owner put on hold or rejected (see the end).

When a section closes an item, delete the item here in the
implementation commit of that section.

## 1. Wrong output, a stopped process, or a failed build on accepted code

96. A lambda whose default calls the lambda itself
    (`const L = (n: i32, b: i32 = n <= 0 ? 0 : L(n - 1)): i32 => n + b;`)
    stops the checker: the stack ends (§440.5 item 3). Rare.
97. A group of local lambdas that call each other, where a
    default calls a member of the group, stops the build with
    `unknown local` (§440.5 item 1). Rare. The same group at
    the top level runs.

108. A method or a store on an element of a fresh dynamic
    array of a value class (`h.arr.slice(0)[0].bump()`,
    `[new V()][0].x = 5`) and on `new R().v` changes storage
    that nothing reads, with no diagnostic (§444.4 item 6).
    Rare.

## 1a. Programs that the checker accepts and `tsc` rejects

99. After `if (p === "x")` on a string-literal alias, a second
    test `p === "y"`, `[p].push("y")`, and a `switch` with
    `case "y"` are accepted; `tsc` gives TS2367, TS2345, TS2678
    (review of §441). The same for a `boolean`, an `i32`, and a
    `string`. Each program runs.

78. A `switch` on `A | null` with a `case null`, each member, and
    one more run-time string label ends the flow; `tsc` gives
    TS2366 or TS2454 (§428.5 item 1). The output equals `node`.
    Contrived: 7 of 1,200 generated programs.

88. A constructor overload signature is not compared with its
    implementation: `constructor(a: string, b: string);
    constructor(a: i32) {…}` checks, and `tsc` gives TS2394
    (§436.4). Rare.

90. A comparison with a string literal that the value cannot
    have is accepted, and `tsc` gives TS2367 or TS2678:
    `const z = b ? "x" : "zz"; z === "typo"`, and the same for
    a joined alias value (§437.2). The checker has no union of
    literals for a `string`. A design item.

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
    `tsc` accepts and the checker rejects: a truth test of a
    `string` or numeric parameter (decided, §447 rule 6);
    `a = undefined` for a parameter of a value type (§450 rule
    7), `name?: T | null`, and a parameter whose type is a type
    parameter (§416.5 item 3); an optional parameter of a
    lambda or of a function type (§406.5 item 2); for a value type,
    an optional parameter with no fact, or `undefined`, at a
    parameter with a default (§412.2), and `x ?? d` and `x ??= d`
    with the presence fact (§412.6 item 1). A message for an
    optional field names `T | null` for a value type (§406.5 item
    5).

113. A read of a place that `tsc` types as `never` (§452.3).
    §453 took the inferred `const` copy and the `switch`
    subject; §454 took the truth test. Uses that `tsc` accepts
    and that stay S011: an
    array literal element (needs one check of each element),
    an element read, a spread, a destructuring, a `const` at
    the top level of a module, `throw new Error(a)`
    (§453.3; §454.3; `specs/tracking/m113-uses-of-a-never-value.md`).
    The Q32 text does not state §453 rule 4a. A member of a generic method call
    and of an assignment is accepted where `tsc` gives
    TS2339 (item 2). `PartialEq` and `Debug` of `hir::Expr`
    are not total, and one `unwrap()` is in the `+` block
    (item 3).

111. A `T | undefined` type (§451, §455, §458). §458 made the
    type legal in each position where `T | null` is legal.
    `tsc` accepts and these stay rejected: JSON of a class with
    such a field (§455.3 item 12), `JSON.stringify` of a value
    with the spelling at its top level, `JSON.parse` to a type
    that holds the spelling, `sort` on such elements, and a
    default parameter of the type (§458.1 rules 3 to 5: each
    has an output that differs from `node`); a descriptor
    member with the spelling below its top level (§458.3 item
    4). §460 took the class index signature, `g &&= undefined`,
    and `case undefined` on a `string | undefined` subject;
    open there (§460.3): no absence fact after
    `x &&= undefined`, and a `switch` on `A | undefined` of a
    class. The text of `b?: A | undefined`
    shows no correction (§455.3 item 5). A `for` declaration
    that stores the absence in its update is S011 in both
    spellings (§451.3 item 2). Open in §456.3: no fact for the
    receiver after a test of an optional chain, a number or a
    `boolean` at the last step in a comparison
    (`if (a?.x === 1)`), and the text of a `string` chain as an
    operand. Open in §457.3: a mixed spelling, and a callback
    with no annotation beside a nullable argument. §459 took
    `Map.get`, `find`, and `findLast` on such a value, and the
    empty `pop` and `shift`. Open there (§459.3): an inferred
    type predicate of a lambda with no result annotation,
    `at` out of range, and the `null` twin of the empty `pop`.

110. A truth test of a nullable value with no false value
    (§447): `xs.at(-1)` for `A[]` has a result type with no
    absence (§447.4 item 5). M116 measured it: `at` is the
    index read, `tsc` reads `T` through the prelude, and the
    owner decision of 2026-09-27 (a miss traps) has a reason
    that holds. A change needs an owner decision.
    A link of an optional chain to a descriptor member in a
    test is S012 (§448.4 item 6). `tsc` accepts each.

70. A nullable string-literal alias `A | null` (§407). Owner
    decision of 2026-12-28 on the scope:
    - a `switch` with `case null`: done, §428;
    - JSON takes `A` and `A | null`: done, §432;
    - the nested positions (an array element, a type argument, a
      `Map` value, an async or generator result): done, §433,
      after the measurement `m70-nested-nullable-alias.md`;
    - a field of a `@ValueType` class, a boundary position,
      `Enum | null`, and `find` on `A[]` stay as they are; they
      are not open items.

102. An assignment in the right operand of `&&` does not count
    for the true path: `let s: string; if (q !== null && f(s = "z")) { print(s); }`
    has S100 "read before assignment"; `tsc` accepts (review
    of §442). Since §442 the same holds for a `let` that one
    link of an optional chain assigns and a later link reads.

109. A group member that writes an outer `let c`, beside a
    member with a parameter `c` that calls it, is S009 "an
    inner declaration hides it"; `tsc` accepts (§445.4
    item 2).

105. In the initializer of a module global with no type
    annotation, a block callback with no annotations that
    declares a `const` lambda with a default, and calls it
    with fewer arguments, has a false S100:
    `const v = [4, 5].reduce((a, n) => { const twice = (x: i32, k: i32 = 2): i32 => x * k; return a + twice(n); }, 1);`
    gives "`twice` expects 0 argument(s)". An annotation on
    the global or on the callback, a call with each argument,
    a function declaration, and the same code in a function
    each run (measured at `487f350d`; review 5 of §443).
    Rare: three conditions.

89. A string-literal alias beside a `string`, forms that
    `tsc` accepts and that are S100 (§437.5 items 2 to 4, 8):
    an alias with `string | undefined` in a conditional and in
    `??`; `if (p === t) return p;` does not narrow `A | null`;
    `v === s` for `v?: A`; `[s, sn()]` with no context type for
    a `string` (the alias form is accepted).

85. Three null forms of a string-literal alias that `tsc`
    accepts are S100 (§431.5): `c = q = b ? null : null` with a
    class place and an alias place; `l = null` for
    `l: X | null` with `X extends A`; and `p = null; const t:
    C | null = p;` (`tsc` narrows `p` to `null`). Rare.

107. `function q(a: i32, c = num(b), b: i32 = 2)` passes the
    check and a call stops the build with "unknown local";
    `tsc` gives TS2373. The annotated form is S016 "unknown name";
    with a global of that name (`c: i32 = b0, b0: i32 = 2`) it
    runs and reads the global (measured at `6cd2c41d`). A function default with no annotation
    that is a lambda reading a parameter has a false S009.
    A method default `b = new Box<T>(this.t)` in a generic
    class is S100; the annotated form runs. `(a = (): string => b, b: string = "x")`
    is S100; `tsc` accepts (reviews 4 and 5 of §443). Rare.

## 3. Gate and test infrastructure

20. Platform runs not recorded: §298.4 item 1 (`cl`), §280.4 item 3
    (Windows), §226.4 items 1–3 (x86-64), §225.4 item 1, C4029 (§183),
    §360.6 item 4 (the compound literal under MSVC), §349.6 item 4,
    §365.5 item 2 (the width of a `long` constant on Linux and Windows),
    §352.4 item 6. The Linux full gate has no record after
    `525f516d`: §407 to §460 did not run on that host. The Windows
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

76. The native compile of one large function in the development
    tier grows with about the square of its size (§425.4 item 2):
    667 ms for a function with 2,000 calls, and 7.4 s for a `main`
    with 2,000 `for…of` loops over generators. Measured at
    `743db338` with a `main` of 20 statements: `run` of 1,000 and
    2,000 generator functions takes 0.23 s and 0.46 s, of 1,000
    and 2,000 functions with a capturing lambda 0.23 s and 0.51 s,
    and of 1,000 and 2,000 plain functions 0.08 s and 0.15 s. The
    time is linear in the count of functions. A function with
    2,000 statements is a contrived size.

## 5a. The collector and the memory surface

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

- A method on a value that no place holds: §444.4 items 1 to 5, 7.
- A lambda default: §443.5 items 3, 4, 7; §445.4 item 1; §446.4 items 1 to 4.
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
- The count of pauses in the collection record: §417.5 items 1, 2.
- The top-level flow before the bodies: §418.4, §418.5 items 4
  and 5, §419.4 items 1 to 3, §420.4 items 1 to 3.
- A string expression: §421.4 items 1 to 5.
- A question mark in string data: §422.4 items 1, 2.
- `Context.free` of a function value and a regex value: §423.5
  items 1 to 5.
- The function tables: §424.4 items 3, 4.
- The method and field tables: §425.4 items 1, 4, 5.
- JSON of a string-literal alias: §432.5 items 2 to 4.
- The nested positions of a nullable alias: §433.5 items 2 to 5.
- The ordered form of a spread: §434.4 items 1 to 6.
- An alias as a string: §437.5 items 1, 5 to 7, 9, 10.
- A `Prefix` in an initializer: §439.6 items 1, 4, 5.
- The owner index of a lambda default: §440.5 item 4.
- A defaulted optional descriptor member: §441.6 items 1 to 7.
- An absent descriptor member: §442.5 items 2 to 4.
- `n ?? "k" ?? "m"` with a nullable `n` is accepted; `tsc` has
  TS2881 (item 101; review of §441).
- A `null`-typed value and its reader: §431.4 items 1 to 6.
- A constructor parameter default: §430.5 items 1 and 2.
- An optional alias parameter: §429.4 items 1 and 2.
- A `switch` on a nullable discriminant: §428.5 items 2 to 7.
- JSON of a nullable value class: §427.5 items 1 to 3.
- The shared JSON helpers: §426.5 items 1 to 6 (the order and the
  count of helper diagnostics in a rejected program, the call fact
  check, paths that no round ran).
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

- Pauses with no budget at the end of a cycle (§357.5 item 2,
  §356.5 items 4, 5; owner decision 2026-12-26: not now). At 10,000
  blocks, tasks, or elements each is 0.4 to 1.5 ms, the length of a
  step. At 100,000 they are 5.3, 17.6, and 12.8 ms (measured at
  `cba5670b`). The prototype of the large blocks made the longest
  pause longer. The work starts again when a `CollectionStats`
  record of a host shows an end pause above 1 ms.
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
