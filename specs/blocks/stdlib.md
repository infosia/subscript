# Standard library — contract

Status: Rev 21, 2026-10-09 (Rev 21 adds §20, the provisional default for modules that reach the outside world; Rev 20 adds §9.11 and §10.9, `Array.of` at fixed arity and `new Map(map)`; Rev 19 adds §8.10 and §9.10, `at`, reference-element `find`/`findLast`, `findLastIndex`, and `flatMap`; Rev 18 adds §19, four more Error classes, `Error.prototype.toString`, and the URI functions; Rev 17 adds §3.1 and §11.4a, `Date` `toJSON`/`toUTCString`/`valueOf`/copy/`UTC(year)`, `toFixed()`, and the global `Infinity`; Rev 16 adds §15.3a, the `RegExp` flag accessors and `toString`; Rev 15 adds §8.9 and §9.9, the ES2022 search-position arguments and aliases; Rev 14, 2026-08-15, Rev 0: 2026-07-24, P9 `Math`/`Date`; Rev 1 adds the §7 stdlib roadmap and the §8 P10 `String` contract; Rev 2, 2026-07-25, adds the §9 P11 `Array` contract; Rev 3, 2026-07-25, reverses the `Map`/`Set` non-goal and cross-references P14 narrow numerics; Rev 4, 2026-07-25, adds the §10 P15 `Map`/`Set` contract; Rev 5, 2026-07-25, adds the §11 P12 `Number`/parsing/`toFixed` contract; Rev 6, 2026-07-25, moves `toString(radix)`/`toExponential`/`toPrecision`/`Math.clz32` from rejected to accepted per Q26; Rev 7, 2026-07-25, reinstates the thirteen Q27 sweep groups across §1, §8, §9, §10 and §11; Rev 8, 2026-07-26, records Q27 as fully implemented and corrects five contract claims the implementations disproved — §12's no-golden-moves, which-stages-touch-the-checker and sort-takes-an-index, §10.4's intersection ordering, and §10.6's allocation list; Rev 9,
2026-07-26, adds the §13 P13 `JSON` contract; Rev 10, 2026-07-26, adds
the §14 P22 `for…of`/spread contract; Rev 11, 2026-07-27, adds the §15
P23 regex contract and removes the `regex` feature from it; Rev 12,
2026-07-27, corrects §15.1's binary-size table a second time — the
+5.12 MB attributed to regex was a mismatched pair, the engine is
632 KB linked, and the 4.25 MiB `CODE_POINT_UTF8` static it displaced
is this runtime's own — adds §15.6a for `find_from_budgeted`, and
withdraws §15.7's claim that the `tsc` gate covers reject entries;
Rev 13, 2026-07-27, follows P24: that static's astral range is gone
(`compiler.md` §22.1), so §15.1's table is pre-P24 history and §14.3
no longer claims the loop allocates nothing — §14.3a states the
astral bound instead; Rev 14, 2026-08-15, adds the §17 R28 binary32
bit-access contract and corrects §0.1's prelude claim for it).
Evidence lands in `specs/tracking/p9-stdlib.md` for §1–§12 and in the
phase's own tracking file thereafter — §15 in
`specs/tracking/p23-regex.md`. *(The blanket "evidence lands in
p9-stdlib.md" was true when this document covered one phase; the P23
Phase Review found §15 citing a tracking file that did not exist, and
`p9-stdlib.md` containing no mention of P23, Q31 or regex.)*

## 0. Design rules (all stdlib, permanent)

1. **The `tsc` side is the ES2022 standard library.** `tsconfig.json`
   already loads `lib: ["ES2022"]`, so `Math` and `Date` are fully
   declared for the editor and the `tsc` gate; the prelude redeclares
   neither global (a redeclaration would collide with the lib). Where
   the subset adds surface the lib lacks, the prelude merges members
   into the lib interface — the `Map`/`Set`/`RegExp` mechanism, and
   §17's two `Math` members. This
   compiler accepts a **deterministic subset** of the lib API with
   sized-type signatures and rejects out-of-subset members and global
   names with a clear S-code — the same shape as rejecting `any`: `tsc` accepts more than
   the language does, never less (invariant 5).
2. **One implementation, both tiers.** Every stdlib operation with a
   runtime component is implemented once, in runtime Rust, and both
   tiers call it through an opaque `subscript_rt_*` symbol. The ship tier
   never emits a direct libm call: clang constant-folds recognized libm
   calls at `-O2` with its own evaluator, which is a silent
   dev-JIT ≠ ship-C divergence hazard *(docs)*; an opaque symbol removes
   the fold. The native-builtin pattern (each builtin a Rust function
   over the engine context) is the one used by Rust-implemented JS
   engines — e.g. Boa, <https://github.com/boa-dev/boa> (builtins read
   at the upstream repository; no external engine is an oracle,
   CLAUDE.md).
3. **Determinism.** Every accepted stdlib operation is deterministic
   given the Context state. Nondeterministic inputs (clock, entropy) are
   Context-owned and host-settable, so tests and replays can pin them.
4. **Result semantics are ECMA-262's** for the accepted subset, unless a
   divergence is recorded in `collisions.md` (Q19/Q20). Formatting stays
   Q14 (runtime `fmt_f64`: shortest round-trip, `NaN`, `Infinity`, and
   `0` for either zero sign, `compiler.md` §95.2).

## 1. P9.1 `Math`

Accepted members (all `f64` in and out unless noted; the checker types
them with sized numerics — the lib's `number` view stays assignable
because the sized aliases erase to `number`):

- Unary: `abs, acos, acosh, asin, asinh, atan, atanh, cbrt, ceil, cos,
  cosh, exp, expm1, floor, log, log1p, log10, log2, round, sign, sin,
  sinh, sqrt, tan, tanh, trunc`
- Binary: `atan2(y, x)`, `hypot(a, b)`, `pow(base, exp)`, `max(a, b)`,
  `min(a, b)` — exactly two arguments (the lib's variadic
  `max`/`min`/`hypot` beyond two are rejected, Q19).
  *(Amended 2026-10-28 by `compiler.md` §201: `max` and `min` take
  any argument count as a fold. `hypot` stays at two arguments.)*
- `random(): f64` — §2
- Constants: `E, LN2, LN10, LOG2E, LOG10E, PI, SQRT1_2, SQRT2`, folded
  by the compiler to `f64` literals with the IEEE-754 bit patterns of
  the C `<math.h>`/Rust `f64::consts` doubles (identical bits; the
  shared HIR literal makes the two tiers agree by construction).

`clz32(x: u32): i32` is accepted (Q26). **`clz32(0)` is `32`** — the
runtime uses Rust's `leading_zeros()` behind an opaque symbol, because
C's `__builtin_clz(0)` is undefined and the ship tier must not emit it.

`imul(a: i32, b: i32): i32` and `fround(x: f64): f64` are accepted
(Q27). Each is an exact duplicate of a spelling the language already
has — `a * b` on `i32`, `x as f32` — and under the owner's rule a
second spelling is not grounds for rejection.

`f32ToBits(value: f64): u32` and `f32FromBits(bits: u32): f64` are
accepted (R28) — §17.

Rejected members (S-code + reject-corpus entries): variadic
`max`/`min`/`hypot` beyond two arguments — the language has no
variadic parameters, which is a missing prerequisite rather than a
cost.
*(Amended 2026-10-28 by `compiler.md` §201: only `hypot` beyond two
arguments stays rejected, because a fold rounds differently.)*

ECMA edge semantics, pinned by golden: `round` is half-toward-+∞
(`round(-2.5) === -2`); `sign(±0) === ±0`; `max`/`min` propagate `NaN`
and order zeros (`max(+0,-0)=+0`, `min(+0,-0)=-0`); `pow(x, ±0) === 1`
for every `x` including `NaN`; `abs(-0) === +0`.

Lowering: `Math.<fn>(…)` is an ambient-namespace intrinsic call →
`subscript_rt_math_<fn>(ctx, args…) -> f64` in both tiers. `Math.<CONST>` is a
member read folded to the literal at check time.

## 2. `Math.random` — Context-seeded, deterministic

`random()` draws from a PRNG owned by the Context: **xoshiro256++**,
seeded by splitmix64 expansion of a `u64` seed; the default seed is
`0x5355_4253_5245_4144` and is part of this contract (the golden pins
the sequence). The draw maps the top 53 bits to `[0, 1)` as
`(x >> 11) as f64 * 2^-53`. A new C API `subscript_rt_ctx_seed_random(ctx,
seed: u64)` reseeds (host replay control). Divergence from JS
(unseedable, implementation-entropy) recorded as Q19; determinism is
what a game replay and the golden corpus both need.

## 3. P9.2 `Date` — the UTC-deterministic subset

A `Date` is an **immutable value** that erases to `i64` epoch
milliseconds (proleptic Gregorian, UTC — C `int64_t`). There is no
timezone database, no locale, and no mutation; on this subset the
semantics equal JS on a UTC host.

Accepted API (lib-shaped; checker signatures sized):

- `new Date(ms: i64)`
- `Date.UTC(year: i32, month0: i32, day?: i32, h?: i32, min?: i32,
  s?: i32, ms?: i32): i64` (month is 0-based, as the lib defines)
- `Date.now(): i64` — current UTC millis from the Context clock
- `getTime(): i64`
- `getUTCFullYear/Month/Date/Day/Hours/Minutes/Seconds/Milliseconds():
  i32`
- `toISOString(): string` — `YYYY-MM-DDTHH:mm:ss.sssZ`, zero-padded,
  years 0000–9999

Rejected (S-code + reject entries): every local-time accessor
(`getFullYear`, `getMonth`, …), every setter (`setTime`, …), `parse`,
`toLocaleString`/`toString` family, the multi-argument constructor
`new Date(y, m, …)` (the lib interprets it in *local* time — accepting
it with UTC semantics would silently change meaning; write
`new Date(Date.UTC(y, m, …))`), and template interpolation of a `Date`
(write `toISOString()`).

Range and errors: valid times are `|ms| ≤ 8.64e15` (the ECMA TimeClip
range) and `toISOString` additionally requires years 0000–9999. Out of
range **traps** with a clear report — there is no Invalid-Date value
(divergence from JS NaN-dates, Q20; invariant 6: early errors).

Clock: the Context holds the `Date.now` source — default is the system
UTC clock; `subscript_rt_ctx_set_now(ctx, ms: i64)` pins it (tests, replays).
Corpus entries do not call `Date.now()` (nondeterministic under the
default); `now()` is covered by runtime unit tests and a both-tier test
with a pinned clock.

Calendar algorithms (civil↔days conversion, day-of-week) are implemented
in runtime Rust with direct unit tests: epoch, leap rules (2000-02-29
valid, 1900 and 2100 not leap, 400-year rule), pre-1970 negatives, and
known weekdays. Lowering: constructor/statics/methods are intrinsics →
`subscript_rt_date_*` on both tiers.

### 3.1 ES2022 additions (2026-09-27)

Origin: the ES2022 gap inventory, batch 3 (owner, 2026-09-27). Each
form is `tsc`-clean at the ES2022 lib (`tsc` 5.9.2).

1. `new Date(d: Date)` is a copy of the value (`new Date(d.getTime())`).
   A `Date` is an immutable value, so the copy is the same `i64`.
2. `Date.UTC(year: i32)` with `month0` omitted: the month is 0, as in
   the ES2017 lib. `Date.UTC(2020)` is `1577836800000`, equal to
   `Date.UTC(2020, 0)`; the two-digit-year rule is the existing one
   (`Date.UTC(99)` is `915148800000`).
3. `valueOf(): i64` is `getTime()`. Its S014 row said "implicit `Date`
   numeric conversion is unavailable". That reason fits an implicit
   conversion (`+d`, `d - e`, a comparison), which stays rejected; it
   does not fit an explicit call (compiler §103).
4. `toJSON(): string` is `toISOString()`, with its range rule: a year
   outside 0000–9999 traps. JavaScript returns `null` only for an
   Invalid Date, which this language does not have (§3). Its S014 row
   gave a scope reason ("outside the checker-owned formatting subset"),
   which is not a reason under compiler §103.
5. `toUTCString(): string` is the RFC 7231 form
   `Www, DD Mmm YYYY HH:mm:ss GMT`, the same civil-date computation as
   `toISOString`. Every year in the TimeClip range formats as
   JavaScript formats it: a year below 1000 or above 9999 has no
   padding beyond four digits, and a negative year carries a `-` sign
   (`-0001`). It does not trap. Its S014 row had the same scope reason
   as `toJSON`. (Decided 2026-09-27: JavaScript defines the form for
   every year, so there is no failure to report.)

Measured on `node` v24.18.0: `new Date(1700000000123)` gives
`toJSON()` `2023-11-14T22:13:20.123Z` and `toUTCString()`
`Tue, 14 Nov 2023 22:13:20 GMT`; `new Date(0)` gives
`Thu, 01 Jan 1970 00:00:00 GMT`; `new Date(-1)` gives
`Wed, 31 Dec 1969 23:59:59 GMT`; `Date.UTC(10000, 0)` gives
`Sat, 01 Jan 10000 00:00:00 GMT`; `Date.UTC(-1, 0)` gives
`Fri, 01 Jan -0001 00:00:00 GMT`; `valueOf()` is `1700000000123`.

Corpus: `a266-date-es2022-additions`, `js-comparable` against `node`.

## 4. Corpus plan (Red first)

Accept: `a40` Math battery (functions, constants, the §1 edge pins,
`NaN`/`-0` formatting); `a41` random sequence (default seed, first
draws); `a42` Date battery (construction via `Date.UTC`, accessors,
`toISOString` round-trips, leap dates, pre-1970). Reject:
three-argument `max`, `getFullYear`, `setTime`, multi-argument `Date`
constructor, `Date` in a template literal — each with its S-code.
Every accept entry stays `tsc`-clean (lib-typed) — the standing gate.

## 5. Gate (pre-registered exit criteria)

1. Standing differential gate byte-exact on every entry including
   a40–a42, both tiers.
2. `tsc -p tsconfig.json` zero errors, unchanged config.
3. The §1 ECMA edge battery and the §2 PRNG sequence are pinned in
   committed goldens; the date unit tests of §3 pass.
4. Reject entries produce their named S-codes.
5. Benchmarks: no ship-row regression (stdlib adds no cost to programs
   that do not use it).

## 6. Staging

P9.1 `Math` (ambient-namespace checker machinery + runtime + a40/a41 +
rejects); P9.2 `Date` (ambient nominal value type + calendar runtime +
a42 + rejects). Phase Review per stage.

## 7. Roadmap — the rest of the standard library (Rev 1)

Ordered by value to game scripts and by machinery dependency; each
phase follows the standing pattern (§0) and the workflow loop
(contract → corpus Red → implement → gate → review). A phase's
detailed contract lands in this file before its implementation opens.

| Phase | Area | New machinery | Status |
|---|---|---|---|
| P10 | `String` methods (§8) | none (extends the Str member surface) | contract below |
| P11 | `Array` methods (§9) | runtime→script comparator/predicate calls (non-escaping closures, C5) | contract below |
| P12 | `Number` statics + `parseInt`/`parseFloat`/`toFixed` | none | contract before open |
| P13 | `JSON` | **none** — §13.1 shows RTTI is unnecessary, since the language has no inheritance and no heterogeneous container, so a serializer monomorphizes at the call site | contract in §13 |
| P15 | `Map`/`Set` | generic reference classes + hashing (owner decision below) | contract before open |

Two phases outside this file share the queue: **P14 narrow numerics**
(`compiler.md` §16 — a type-system extension, not stdlib) and the
tracked `bindgen` follow-ups. P14 is sequenced first among them
because a production C header with a single `uint8_t` field cannot be
bound until it lands.

**`Map`/`Set` — non-goal reversed (owner decision 2026-07-25.)** They
were listed as a non-goal on the grounds that they need general
generics and that `T[]`/`FixedArray` are the containers. Evidence
against that: game scripts do sparse associative lookup constantly
(entity id → object, asset name → handle) and the only alternative
today is a linear scan or parallel arrays; and the language already
monomorphizes generic functions and generic value classes at check
time (`a12`), with `Array.map`'s `U` inferred from a closure return
(P11), so "general generics" overstates the gap. What is genuinely new
is a **generic reference class with methods plus hashing**; per-kind
key equality is already defined (Q22's `indexOf` rule). The contract
lands here before implementation opens and must state the iteration
order rule (JS `Map`/`Set` are insertion-ordered — determinism, §0.3,
requires pinning it), the key-kind whitelist, and the growth/rehash
policy under the no-implicit-GC memory model.

**`RegExp` — non-goal reversed (owner decision 2026-07-27).** It was a
permanent non-goal; §15 contracts it, **unconditionally**. The evidence
the reversal required is in §15.1: both constraints the
`js-api-sweep.md` audit recorded as unchecked were checked and both
resolve in favour of adoption. The one real cost — **+632 KB of linked
binary**, of which `regress` is 501 KB — is charged by the linker to
the programs that actually call regex, which is why §15.2 has no build
switch. *(This paragraph said +5.12 MB and 80 bytes, from the table
§15.1 corrected on 2026-07-27: that comparison was an unmatched pair
and charged regex for a 4.25 MiB static this runtime then linked for
any program that touches a string. P24 has since removed that static's
astral range — `compiler.md` §22.1 — so a shipped binary is 4.19 MB
smaller than any figure in §15.1's table.)*

**Stdlib non-goals** (permanent unless revised with evidence):
`Intl`/locale- and Unicode-table-dependent behavior
(collation, locale-sensitive case — Q21 covers non-locale case), `Promise` (C8:
coroutines), `console` (the language has `print`), `Symbol`,
`Proxy`/`Reflect`, `eval`/`Function`, `BigInt` (`i64`/`u64` exist).

## 8. P10 — `String` methods

Semantics rule (**Q21**): the language's strings are immutable UTF-8
byte strings; every index, length, and code unit in the accepted
subset is a **byte** measure — the standing meaning of the existing
`length`/`slice`. Programs whose indices stay in ASCII behave exactly as JS; on
non-ASCII text the values diverge from JS's UTF-16 units (recorded,
not hidden). Case mapping and `trim` whitespace are full Unicode (Q21).
Argument errors **trap** (no NaN/RangeError values) — with `slice` the
one exception, below.

Accepted members (checker: intrinsic member calls on `Type::Str`;
runtime `subscript_rt_str_*`, one implementation, both tiers; every method
returning a string allocates via the Context):

- `slice(start?: i32, end?: i32): string` — **JS negative/clamp
  rules**: negative offsets count from the end, out-of-range offsets
  clamp, and a reversed pair gives `""`. Off a UTF-8 boundary it still
  **traps** (Q5, C6). *(Changed by P18 and recorded 2026-07-26. It
  previously trapped on any out-of-range offset. The change was made
  by the stage-2 implementer so `a64` could print `substring` and
  `slice` on the same inputs, and it went in unrecorded — the P18
  Phase Review found it. It is kept rather than reverted for two
  reasons: it is what node does, and `T[].slice` already specified
  "JS negative/clamp rules" (§9), so string `slice` trapping while
  array `slice` clamped was an inconsistency inside one language.
  The cost is real and is stated here rather than hidden: an
  out-of-range `slice` used to be an early error and is now silent,
  which is a step away from invariant 6, and it is the second
  accepted-behaviour change P18 made — `$` substitution is the
  other.)*
- `indexOf(needle: string, from?: i32): i32` — byte index or −1;
  `from` defaults 0, clamped to `[0, length]` (negative → 0)
- `lastIndexOf(needle: string, position?: i32): i32` — `position` added
  by §8.9
- `includes(needle: string, from?: i32): boolean`
- `startsWith(needle: string, position?: i32): boolean`,
  `endsWith(needle: string, endPosition?: i32): boolean` — byte
  offsets (the position arguments were added by Q27)
- `charCodeAt(i: i32): i32` — the byte value 0–255 (Q21; JS returns
  the UTF-16 unit); out of range traps (JS returns NaN)
- `split(sep: string, limit?: i32): string[]` (`limit` added by §8.9)
  — no-match → `[whole]`; adjacent,
  leading and trailing non-empty separators produce empty strings (JS
  semantics). An **empty separator returns one piece per UTF-8 code
  point** (§95.3); `"".split("")` is `[]`. Every piece starts and ends
  on a UTF-8 boundary, which is `slice`'s rule applied at every
  position. ASCII matches JS; a supplementary character differs from
  JS's UTF-16 units under Q5
- `trim/trimStart/trimEnd(): string` — ECMA WhiteSpace + LineTerminator
  (Q21): `U+0009`, `U+000A`, `U+000B`, `U+000C`, `U+000D`, `U+0020`,
  `U+00A0`, `U+1680`, `U+2000`–`U+200A`, `U+2028`, `U+2029`, `U+202F`,
  `U+205F`, `U+3000`, `U+FEFF`. Note `U+0085` (NEL) is **not** in the
  set — Rust's own `trim` would remove it, so the predicate is written
  out rather than delegated
- `repeat(n: i32): string` — `n < 0` traps; `repeat(0)` is `""`
- `padStart(len: i32, pad?: string): string`, `padEnd` — `pad`
  defaults `" "`; byte lengths; already-long-enough → unchanged.
  An **empty `pad` returns the receiver unchanged at every `len`**
  (§95.1), as ECMA's StringPad does. The result is a fresh Context
  allocation of the receiver length when no bytes are added
- `toUpperCase(): string`, `toLowerCase(): string` — Unicode Default
  Case Conversion, including the special-casing table (Q21)
- `replace(pat: string, repl: string): string` — first occurrence, no
  regex. An empty `pat` matches once at the start, on an empty
  receiver too (§95.3). **`$` in the replacement is interpreted**
  (Q27): `$$`, `$&`, `` $` ``, `$'`. `$1`–`$9` stay literal, which is
  ECMA's own behaviour for a string pattern — it has no capture
  groups — so no regex engine is involved
- `replaceAll(pat: string, repl: string): string` — all occurrences,
  with no rescan of the replacement; the same `$` substitutions as
  `replace`. An **empty `pat` matches every UTF-8 code-point
  boundary**, both ends included (§95.3); `"".replaceAll("", r)` is
  `r`. ASCII matches JS; a supplementary character differs from JS's
  UTF-16 units under Q5

Added by Q27 (2026-07-25) — all byte-indexed, following Q5:

- `substring(start: i32, end?: i32): string` — **not** `slice`:
  negative arguments clamp to `0` and a reversed pair is swapped, so
  `"hello".substring(-2, 3)` is `"hel"` where `slice(-2, 3)` is `""`
  (measured, node v24.18.0). Off a UTF-8 boundary traps, as `slice`
  does
- `substr(start: i32, length?: i32): string` — negative `start` counts
  from the end; a non-positive `length` gives `""`; boundary trap
- `charAt(i: i32): string` — the code point **starting at byte `i`**;
  out of range is `""`, which is JS's own answer and needs no miss
  value; off a code-point boundary traps
- `codePointAt(i: i32): i32` — the code point starting at byte `i`;
  out of range **traps** (JS returns `undefined`), as `charCodeAt`
  already does; off a boundary traps
- `concat(other: string): string` — one argument, matching `Array`'s
- the position argument of `startsWith(needle, position?)` and
  `endsWith(needle, endPosition?)` — byte offsets

`replace`/`replaceAll` now **interpret `$` in the replacement**,
closing the divergence Q21 recorded: `$$` is a literal `$`, `$&` the
match, `` $` `` the prefix, `$'` the suffix. `$1`–`$9` are **not**
substituted — that is ECMA's behaviour for a string pattern, which has
no capture groups, so this needs no regex engine (verified:
`"a-b".replace("-", "[$1]")` is `"a[$1]b"`).

*(`at` is accepted by §8.10: out of range traps, as `codePointAt`
does.)* `normalize()` and `normalize("NFC")` are accepted by
`compiler.md` §193; another form is rejected. `localeCompare` and
`toLocaleUpperCase`/`LowerCase` (locale data) are rejected — each a
missing prerequisite rather than a cost. The `subscript:text` module
(`compiler.md` §193) gives grapheme counts and grapheme slices. `match` and `matchAll` are rejected
for the **result type** §15.3 names, not for a missing engine.
*(Corrected 2026-09-10 by `compiler.md` §103.3. This paragraph listed
`match`/`matchAll`/`search` together as needing "a regex engine".
P23 shipped the engine on 2026-07-27, and `search` is accepted
(§15.3) and runs on both tiers.)* `String.fromCharCode`/`raw` and
`String` as a value or constructor are rejected through the standing
unknown-name paths (S100; behavior pinned by unit test — a dedicated
S014 is a follow-up if the diagnostic proves confusing).

Corpus: `a43` string battery — every accepted member incl. the edges:
`indexOf` miss −1 / empty needle 0 / `from` clamp; `lastIndexOf`;
`split` no-match, adjacent separators, trailing separator; `trim`
family boundaries; `repeat(0)`; `pad*` exact/longer/shorter and
two-arg; case round-trip; `replace` vs `replaceAll` multiplicity; `$`
substitution (**revised by Q27** — the entry previously pinned a
literal `$&`, and closing that divergence moved `a43`'s golden line
`repdollar x=$&` to `repdollar x=1` under the `compiler.md` §2
golden-change procedure; the corpus source's assertion is unchanged).
`a64` covers the rest of the Q27 String surface. Rejects:
`localeCompare`, `match`, `toLocaleUpperCase` — each S014;
`r25-string-substring` was **removed**, `substring` now being accepted.
Trap paths (`charCodeAt` OOB, `repeat(-1)`, and Q27's
`charAt`/`codePointAt` off a UTF-8 boundary and `codePointAt` OOB) are
cross-tier cemit tests (identical kind/message/position), not corpus
entries. §95's entries `a194`–`a197` cover the empty pad, the empty
separator and pattern, zero formatting, and the UTF-8 boundaries.

Gate (pre-registered): standing differential gate byte-exact incl.
`a43`; `tsc` zero errors unchanged config (every accepted call types
under lib ES2022); reject entries at pinned S014 positions; trap
identity across tiers for the four trap paths; §5 item 5 benchmarks
(`specs/blocks/benchmarks.md`) — no ship-row regression.

### 8.9 Search positions, `split` limit, and two aliases (2026-09-27)

Origin: the ES2022 gap inventory of 2026-09-27; the owner chose the
batch order and the design answers on that date. Each form is
`tsc`-clean at the ES2022 lib (measured with `tsc` 5.9.2), and each
was rejected with S100 before this section (measured on the checker at
`48c802c`).

1. `lastIndexOf(needle: string, position?: i32): i32`. `position` is a
   byte offset (Q5). It defaults to the length, and is clamped to
   `[0, length]` (a negative value is 0). The result is the largest
   byte index `i <= position` where `needle` starts, or −1. An empty
   `needle` gives `min(position, length)`. Measured on `node` v24.18.0
   for ASCII: `"abcabc".lastIndexOf("c", 3)` is 2, with 100 is 5, with
   −5 is −1, `lastIndexOf("a", 0)` is 0, `lastIndexOf("", 2)` is 2, and
   `lastIndexOf("", 99)` is 6.
2. `split(sep: string, limit?: i32): string[]` and
   `split(sep: RegExp, limit?: i32): string[]`. The result is the first
   `limit` pieces of the unlimited split. `limit` follows JS's ToUint32:
   0 gives `[]`, and a negative `limit` is its `u32` value, so −1 does
   not limit (owner decision, 2026-09-27: follow JS). Measured on
   `node`: `"a,b,c".split(",", 2)` is `["a","b"]`, with 0 is `[]`, with
   −1 is `["a","b","c"]`; `"a1b2c".split(/\d/, 1)` is `["a"]`; and
   `"abc".split("", 2)` is `["a","b"]` (one piece per code point,
   §95.3).
3. `trimLeft()` and `trimRight()` are `trimStart()` and `trimEnd()`.
   Both are `@deprecated` in the lib, as `substr` is, and Q27 accepted
   `substr` (owner decision, 2026-09-27).

### 8.10 `at` (2026-09-27)

Origin: the ES2022 gap inventory, batch 5 (owner, 2026-09-27: an `at`
miss traps).

`at(i: i32): string` is the code point starting at byte `i`; a
negative `i` is `length + i`. Out of range **traps**, as `codePointAt`
does; off a code-point boundary traps, as `charAt` does. The ES2022 lib
types the result `string | undefined`; the prelude declares
`at(index: i32): string` on `String`, and a merged interface's later
overload is tried first, so `tsc` reads the result as `string`
(measured: `const s: string = "abc".at(0)` is `tsc`-clean with the
augmentation). Measured on `node` v24.18.0: `"abc".at(-1)` is `c`,
`"abc".at(5)` is `undefined`; `"héllo".at(1)` is `é`, which is also the
code point at byte 1 here.

## 9. P11 — `Array` methods (Q22)

### 9.0 The `Array` namespace

*(Added 2026-09-11 by `compiler.md` §107.)* An array binding pattern —
`const [a, b] = xs` — reads a `T[]` through the ordinary checked
index, so a short source takes `index-out-of-bounds` where JS binds
`undefined`. §107.2 owns the semantics.


*(Added 2026-09-10 by `compiler.md` §105.)* `Array` binds to a builtin
namespace through ordinary name resolution, in **value** position.
`Array<T>` in type position stays a builtin that no declaration
shadows.

**`Array.from(source)`** takes `T[]`, `FixedArray<T, N>`, `Set<T>`, or
a `string`, which yields one code point per element. The result is a
fresh `T[]`, for every source, and the source is evaluated once.
`compiler.md` §105.2 owns the rule and §14.3 owns the traversal.

A bare `Map` source is rejected (§104.1), a `Generator<T>` source by
§14.4's single-use rule, and a `keys()`/`values()` view by §14.1.
`Array.isArray` and `Array.of` are rejected and are **candidates**,
each naming the measurement that decides it (`compiler.md` §105.3).
`new Array<T>(n)` is rejected: the language has no array hole.


**New machinery: runtime→script closure invocation.** A language
closure is a `(code, env)` pair (C5, non-escaping). Array methods
pass it to the runtime, which calls it synchronously per element
through the language calling convention `(ctx, env, args…)` — the
same shape the P5.2b callback trampoline already invokes. Non-escape
holds by construction (the closure is only called during the method
call). After every callback return the runtime checks the Context
trap flag and stops immediately if set (the trap surfaces through
the standing per-call check in generated code; kind/message/position
identical across tiers — a trapping-callback cross-tier test is part
of the gate).
The runtime roots a result it holds across a callback (`compiler.md`
§8.1e rule 1), so `Context.collect()` in the callback keeps it.

Accepted members on `T[]` (checker: `ArrFn` intrinsics; runtime
`subscript_rt_arr_*`, one implementation, both tiers):

Without closures —
- `indexOf(x, fromIndex?)/lastIndexOf(x, fromIndex?)/includes(x, fromIndex?)`
  (`fromIndex` added by §9.9): scalars by value, strings
  by content (`str_eq`), `Date` by millis, reference classes by
  identity. `indexOf`/`lastIndexOf` use JS `===` per kind;
  **`includes` uses SameValueZero** (Q22, revised 2026-07-25) and so
  finds `NaN`, as JS does. The two rules differ in that one case only.
- `join(sep?): string` — `sep` defaults `","`; elements formatted by
  the Q14 rules (the `${…}` formatting); `toString()` is `join(",")` (§9.9)
- `slice(start?, end?): T[]` — JS negative/clamp rules; fresh array
- `fill(x, start?, end?)`, `reverse()` — in place; return the
  receiver
- `concat(other: T[]): T[]` — exactly one array argument

With closures (**two arities accepted since Q27**: every callback
below also takes a trailing `index: i32`. The lib's third `array`
parameter stays rejected — it hands the callback a reference to the
container being iterated, against C5) —
- `forEach(f: (v: T) => void): void`
- `map(f: (v: T) => U): U[]` — `U` inferred from the closure return
- `filter(f: (v: T) => boolean): T[]`
- `reduce(f: (acc: U, v: T) => U, init: U): U` — **`init` is
  required** (the lib's no-init overload changes meaning by arity;
  rejected, Q22)
- `some/every(f: (v: T) => boolean): boolean`
- `findIndex(f: (v: T) => boolean): i32` — −1 on miss
- `sort(cmp: (a: T, b: T) => i32)` — **comparator required** (the
  lib's no-argument sort coerces elements to strings — rejected,
  Q22); stable (runtime merge sort); in place; returns the receiver

Added by Q27 (2026-07-25):

- `reduceRight(f: (acc: U, v: T) => U, init: U): U` — `init` required,
  by the same rule that requires it on `reduce`
- `splice(start: i32, deleteCount?: i32): T[]` (`deleteCount` optional
  by §9.9) — **delete-only**,
  returning the removed elements as a fresh array. JS's variadic
  insert form (`splice(1, 2, 9, 9, 9)`) needs variadic parameters,
  which the language does not have; this is a recorded subset, not
  parity
- `shift(): T` — **traps when empty**, exactly as `pop` already does
  (Q4/Q15), so JS's `undefined` never has to be represented. *(§196 and
  §219: a reference or `string` element gives `T | undefined`.)*
  *(Amended 2026-10-27 by `compiler.md` §196: on a reference element,
  `pop()` and `shift()` give `T | undefined` and do not trap.)*
  *(Amended by `compiler.md` §459.1 rule 1a: the same holds for an
  element with the `undefined` spelling and no counted value.)*
- `unshift(x: T): i32` — **one element**, matching `push`; returns the
  new length. JS's variadic form is the same missing prerequisite as
  `splice`'s.
  *(Amended 2026-10-28 by `compiler.md` §201: `push` takes any
  argument count. `unshift` stays at one element: a sequence of
  one-element calls moves the elements once per argument.)*
- `copyWithin(target: i32, start: i32, end?: i32): T[]` — JS
  negative/clamp rules, in place, returns the receiver
- **the index parameter on callbacks**: `f(v: T, i: i32)` is accepted
  wherever `f(v: T)` is
- the `every` family on `FixedArray`

Rejected (S014, Q22/Q27): no-argument `sort`, no-init `reduce`
(each changes meaning with arity); `find`/`findLast` on a **scalar**
`T[]` (a scalar has no miss value — `T | null` does not cover scalars;
use `findIndex`; a reference-class `T` is accepted by §9.10, and a
`string` by `compiler.md` §219); `flat`
(the depth appears in the result type, so a runtime depth cannot be
typed — undecided rather than refused, `js-api-sweep.md`; `flatMap`,
whose depth is always 1, is accepted by §9.10); `entries` (no tuple type);
**`keys`/`values` are accepted by Q30 as the direct subject of a
`for…of` and rejected elsewhere**; and the **`array`
parameter on callbacks** — `f(v, i)` passes a value and an index, but
`f(v, i, arr)` hands the callback a reference to the container being
iterated, which is the defect the P15 review found in aggregate
`Map.forEach` and contradicts C5's non-escaping-by-construction rule.

Corpus: `a44` no-closure battery (equality per element kind, join
formatting, slice negatives, fill/reverse/concat); `a45` closure
battery (map type change f64→string, filter, reduce with init,
some/every short-circuit order, findIndex, sort stability — equal
keys keep input order, pinned). Rejects: no-arg `sort`, `find`,
no-init `reduce` — S014 each; `r32` was **repurposed** by Q27 stage 3
from rejecting `splice` outright to rejecting its variadic insert
form. Trapping-callback cross-tier
test (a callback that traps mid-`map`: identical trap tuple both
tiers) in cemit tests, not corpus.

Gate (pre-registered): standing gate byte-exact incl. a44/a45; `tsc`
zero errors unchanged config; sort-stability pinned; the
trapping-callback tuple identical across tiers; reject entries at
pinned S014 positions; §5 item 5 benchmarks
(`specs/blocks/benchmarks.md`) — no ship-row regression.

### 9.9 Search positions, one-argument `splice`, and `toString` (2026-09-27)

Origin and measurement as §8.9. Each form is `tsc`-clean and was
rejected with S100.

1. `indexOf(x: T, fromIndex?: i32): i32` and
   `includes(x: T, fromIndex?: i32): boolean`. `fromIndex` defaults to
   0; a negative value is `length + fromIndex`, clamped to 0; a value
   at or past the length gives −1 or `false`. The equality rules of
   this section do not change: `includes` keeps SameValueZero. Measured
   on `node`: `[1,2,3,1,2].indexOf(1, 1)` is 3, with −2 is 3, with −100
   is 0, `indexOf(2, 99)` is −1; `[NaN,1].includes(NaN, 0)` is `true`,
   with 1 is `false`.
2. `lastIndexOf(x: T, fromIndex?: i32): i32`. `fromIndex` defaults to
   `length − 1`; a value at or past the length is `length − 1`; a
   negative value is `length + fromIndex`, and a result below 0 gives
   −1. Measured: `lastIndexOf(1, 2)` is 0, with −3 is 0, with −100 is
   −1, `lastIndexOf(2, 99)` is 4.
3. `splice(start: i32)` deletes from the normalized `start` to the end
   and returns the removed elements, as JS does. `start` keeps the
   existing negative and clamp rules. Measured: `[1,2,3,4,5].splice(2)`
   returns `[3,4,5]` and leaves `[1,2]`; `[1,2,3].splice(-1)` returns
   `[3]`; `[1,2].splice(9)` returns `[]`.
4. `toString(): string` is `join(",")` for every element type that
   `join` accepts, and is rejected where `join` is. A nested array is
   one: `join` rejects it with S014, so `[[1,2],[3]].toString()` (`node`
   gives `"1,2,3"`) stays rejected with it. Measured: `[1,2].toString()`
   is `"1,2"`.

Corpus: `a264-string-array-search-positions` covers §8.9 and §9.9 with
ASCII text, except the nested-array `toString`, and is `js-comparable`
against `node`.

### 9.10 `at`, `find`/`findLast` on a reference element, `findLastIndex`, `flatMap` (2026-09-27)

Origin and owner decision as §8.10.

1. `at(i: i32): T`: a negative `i` is `length + i`; out of range
   **traps**, as an index read, `pop`, and `shift` do. The prelude
   declares `at(index: i32): T` on `Array<T>`, so `tsc` reads the
   result as `T`. Measured: `[1,2,3].at(0)` 1, `.at(-1)` 3, `.at(3)` and
   `.at(-4)` `undefined`.
2. `find(f: (v: T, i: i32) => boolean): T | undefined` and
   `findLast(…)` for a **reference-class** `T` (and any nullable-capable
   `T`): `undefined` on a miss, by the `Map.get` rule (§10.5). *(Amended
   2026-10-26 by `compiler.md` §195.5: the result has the `undefined`
   spelling, and a nullable `T` is rejected.)* A program tests the
   result with `=== undefined`, `== null`, or `??`. A scalar `T` stays rejected. The
   reason of Q22 ("a scalar has no miss value") does not reach a
   reference element (compiler §103). `findLast` is ES2023, so the
   prelude declares it on `Array<T>`.
3. `findLastIndex(f: (v: T, i: i32) => boolean): i32`: the last index
   where `f` is true, or −1, scanning from the end. ES2023; the prelude
   declares it. Measured: `findIndex` 0, `findLastIndex` 2, a miss −1.
4. `flatMap<U>(f: (v: T, i: i32) => U[]): U[]`: the concatenation of the
   callback results in order; the depth is always 1. A callback that
   returns a non-array `U` (the lib's `U | ReadonlyArray<U>`) and a
   `thisArg` stay rejected. Measured: `[1,2,3].flatMap(v => [v, v*10])`
   `[1,10,2,20,3,30]`; `[1,2].flatMap(v => [])` `[]`;
   `[[1],[2]].flatMap(v => v)` `[1,2]`; the index argument `[0,1]`.

`FixedArray` gains none of these members: it keeps the eight
closure-taking members that §9 Stage 6 names, and a call of `at`,
`find`, `findLast`, `findLastIndex`, or `flatMap` on it stays rejected.

Corpus: `a268-array-string-at-find-flatmap`, `js-comparable` against
`node` where no miss traps; the traps go in unit or three-engine tests.

### 9.11 `Array.of` at fixed arity (2026-09-27)

Origin: the ES2022 gap inventory, batch 5; `compiler.md` §105.3 named
this form a candidate at fixed arity after a measurement of the
dispatch and inference cost.

1. `Array.of<T>(): T[]` is `[]` with element type `T`; the type
   argument is required, as for an empty literal with no context.
2. `Array.of(v: T): T[]` is `[v]`; `T` comes from `v`, or from the type
   argument.
3. Two or more arguments stay rejected: the variadic prerequisite of
   Q19/Q27 is unchanged.
   *(Amended 2026-10-28 by `compiler.md` §201: two or more arguments
   give the array literal of the arguments.)*
4. The measurement §105.3 asks for: each form lowers to the LIR of the
   array literal it equals, so the runtime cost is that literal's; the
   checker's time over the corpus is measured before and after and
   recorded.

Measured on `node` v24.18.0: `Array.of()` `[]`, `Array.of(7)` `[7]`,
`Array.of(1, 2)` `[1,2]`. `tsc` 5.9.2 accepts `Array.of<i32>()`,
`Array.of<i32>(7)`, and `Array.of(7)`.

### 9.12 A zero-length store (2026-10-07)

`xs.length = 0` as a statement clears a dynamic array in place
(`compiler.md` §174); a counted element is released as a discarded
removal releases it. Every other length store is rejected at the
`ArrayLengthStore` site: a nonzero length can grow the array, and
JavaScript fills the new slots with holes, but this language has no
hole value. Use `splice` or `pop` to remove elements. The assignment as
an expression and a compound length store are rejected at the same
site. Accept `a344`; trap `t102`; reject `r395`.

## 10. P15 — `Map` / `Set` (Q24)

Owner decision 2026-07-25 reversed the non-goal (§7). This is the
stdlib's first **generic reference class with methods**, and its first
**hash container**; the design rules of §0 apply unchanged (one runtime
implementation behind opaque `subscript_rt_*`, deterministic, ECMA semantics
for the accepted subset, `tsc` sees the ES2022 lib).

### 10.1 Shape

`Map<K, V>` and `Set<K>` are **reference classes** (heap, Context
memory, manual lifetime — C2's plain-`class` side), monomorphized on
first use exactly as `a12`'s generic value class is. `new Map<K, V>()`
allocates *(`new Map()` with a contextual `Map<K, V>` infers `K` and
`V`: `compiler.md` §197, 2026-10-27)*; `Context.free` frees; `Context.collect()` reclaims an unreachable
one. The `K`/`V` monomorphization means there is no boxing and no
type erasure: a `Map<i32, Vec3>` stores `i32` keys and `Vec3` values
inline.

### 10.2 Key kinds (whitelist) — Q24

A key type must have a defined equality **and** a defined hash. The
whitelist is exactly the kinds Q22 already defines equality for:

- sized integers (`i8`…`u64`), `boolean`, `enum` — by value
- `f32`/`f64` — by **SameValueZero** (Q24, revised 2026-07-25), which
  is what JS uses for `Map`/`Set` keys: `NaN` equals itself, so a `NaN`
  key is retrievable and every `NaN` payload is the same key. A literal
  `NaN` key is **accepted** — the earlier rejection existed only
  because the entry would have been unreachable under `===`.
  `+0` and `-0` are one key, and **`-0` normalizes to `+0` on insert**
  so `forEach` reports `0` as JS does.
- `string` — by content, hashed over the UTF-8 bytes
- `Date` — by millis (its erased `i64`)
- reference classes — **by identity** (the handle), never structurally

Rejected as key types (S014, naming Q24): `f16` (storage-only, Q23 —
no arithmetic domain, and its `as f32` widening would make two
distinct `f16` bit patterns collide silently), `T[]`, `FixedArray`,
value classes (`@ValueType` — structural equality is not defined for
them and identity is meaningless for a copied value), `object`
(boundary-opaque), function types, `Nullable<T>`, `void`.

`V` has no whitelist: any type the language can store in a field can
be a value, including value classes and `T[]`.

### 10.3 Iteration order — insertion order, pinned

JS `Map`/`Set` iterate in insertion order; §0.3 requires determinism,
so this is **normative here**, not an implementation accident: entries
iterate in the order they were first inserted; re-assigning an
existing key (`set` on a present key) **keeps its original position**;
`delete` removes it, and re-inserting the same key appends it at the
end. The container therefore carries an insertion-ordered entry vector
alongside its index — a golden pins the order across insert /
overwrite / delete / re-insert.

### 10.4 Accepted API

`Map<K, V>`: `new Map<K, V>()`, `size: i32`, `get(k): V | undefined`
(reference-class `V`; `compiler.md` §195.5) — see 10.5 for scalars, `set(k, v): Map<K, V>`
(returns the receiver, as the lib does), `has(k): boolean`,
`delete(k): boolean`, `clear(): void`, `forEach(f: (v: V, k: K) =>
void): void` (the lib's third `map` callback parameter is not
accepted, as Q22 fixes callback arities).

`Set<K>`: `new Set<K>()`, `size: i32`, `add(k): Set<K>`,
`has(k): boolean`, `delete(k): boolean`, `clear(): void`,
`forEach(f: (k: K) => void): void`.

**`new Set<K>(source)`** *(added 2026-09-10 by `compiler.md`
§103.1)*, where `source` is `K[]`, `FixedArray<K, N>`, `Set<K>`, or —
for `Set<string>` — a `string`, which yields one code point per
element. The result is a fresh `Set<K>` in first-occurrence order.
Duplicates collapse under SameValueZero and `-0` normalizes to `+0`,
both by the rules `add` already applies. `compiler.md` §103.1 rule 4
owns the lowering, and no iterator object is created on any tier.

A **`Map` source is rejected**: stock `tsc` answers TS2769, because
`Map<K, V>` is `Iterable<[K, V]>` and not `Iterable<K>`, so
invariant 5 excludes it. A **`Generator<K>` source is rejected** by
§14.4's rule — a generator is single-use, and construction is a value
expression. **`new Map(source)` stays rejected in every form**: a
pair element needs a tuple type. *(Except `new Map(otherMap)`, which
§10.9 accepts: it needs no user-visible tuple.)* A pair-array literal source
(`new Map([["a", 1]])`) reaches this rejection before the array element
check (`compiler.md` §173 rule 2); construct an empty Map, then call
`set`. Reject entry `r390`.

Added by Q27 (2026-07-25):

- `Map.groupBy<K, T>(items: T[], f: (v: T) => K): Map<K, T[]>` — `K`
  must be a §10.2 key kind. `Object.groupBy` stays rejected: it
  returns a null-prototype object, which is not a type this language
  has
- ES2024 set algebra on `Set<K>`: `union`, `intersection`,
  `difference`, `symmetricDifference` returning a fresh `Set<K>`, and
  `isSubsetOf`, `isSupersetOf`, `isDisjointFrom` returning `boolean`.
  The argument is a `Set<K>`, not JS's "set-like" duck type, which
  would need a protocol the language does not have. **Result order is
  normative**, as §10.3 requires of all traversal, and is ECMA's.

  Three of the four are **receiver order first, then the argument's
  contribution**: `{1,2,3}` against `{3,4}` gives union `1,2,3,4`,
  difference `1,2`, symmetric difference `1,2,4`.

  **`intersection` is the exception: it iterates the *smaller* set,
  with a tie going to the receiver.** *(Corrected 2026-07-26. This
  entry originally said all four were receiver-first. The measurement
  it was written from — `{1,2,3}` against `{3,4}`, yielding `3` —
  cannot distinguish the two rules, and the generalization was wrong.)*
  A discriminating case, measured on node v24.18.0:
  `{5,4,3,2,1}.intersection({1,3})` is `1,3`, which is the argument's
  order because the argument is smaller; receiver-first would give
  `3,1`. At equal sizes the receiver wins:
  `{9,8,7}.intersection({7,8,9})` is `9,8,7`.

  The consequence is that `intersection`'s output order depends on the
  operands' relative sizes. That is still deterministic — sizes are —
  so §0.3 holds, but it is worth stating because it is not what the
  other three do

Revised by Q30 (2026-07-27): **`for…of` over a `Map` or `Set` is
accepted**, as are `keys()`/`values()` in its direct subject position,
and all of them **fuse into the traversal `forEach` already uses** —
same order (§10.3), same mutation rule (§10.7), no iterator object.

Still rejected (S014): `entries()` and construction from an iterable
(`new Map([[k, v]])`). Both need a **tuple type**, which the language
does not have; neither is waiting on an iterator protocol, and the
earlier text saying so was wrong.

### 10.5 The miss problem — `get` on a scalar value type

`get` must report "absent". For a reference-class `V`, `V | null`
carries it (C7), and `string` takes the same form (`compiler.md` §219).
For a **scalar** `V` there is no miss value — the
same problem Q22 solved by rejecting `find` in favour of `findIndex`.
Rule: `get` returns `V | undefined` **only where `V` is a
nullable-capable type**: a type whose `| null` form shares its
nullable-pointer representation (`compiler.md` §123.1 rule 1), and
that is not itself nullable (`compiler.md` §195.5 rule 3, amended
2026-10-26). For every other `V`, `get` is rejected (S014) and the program uses `has` plus a total accessor:
*(Amended by `compiler.md` §459: a `V` with the `undefined` spelling
is accepted, and the result is `V`.)*

- `getOr(k, fallback: V): V` — this contract's addition, not a lib
  member. It is `tsc`-clean because it is declared in the prelude's
  ambient `Map` augmentation, and it is total for every `V`.

The alternative — returning a zeroed `V` on a miss — is rejected: it
is silently wrong for a program that stores zero as a real value.

### 10.6 Hashing and growth

One runtime implementation, both tiers, behind opaque `subscript_rt_map_*` /
`subscript_rt_set_*`. Open addressing or bucketed chaining is the
implementer's choice; what this contract fixes is the observable
behaviour:

- The hash function is **the runtime's own**, deterministic and
  seed-free (a per-Context random seed would break the golden corpus
  and replays — §0.3). It is not exposed to script.
- Growth allocates from Context memory and **never runs unbidden**
  (invariant 2). There is no incremental rehash triggered by an
  unrelated operation. *(Corrected 2026-07-26: this said "a `set`/`add`
  may allocate, nothing else does", which stopped being true when Q27
  added operations that produce fresh containers.)* The operations
  that allocate are `set`/`add`, `Map.groupBy` (the result `Map` and
  each group's `T[]`), and the four set-algebra operations (the result
  `Set`). Each of those **owns its storage** and never aliases an
  operand's — the P15 review found the opposite defect in aggregate
  `Map.forEach`, where a raw pointer into live entry storage made the
  two tiers disagree.
- A key's hash is a pure function of its value/identity, so the same
  program produces the same iteration order and the same output on
  both tiers — the standing gate checks that byte-for-byte.
- Mutating a reference-class key after insertion does not move it
  (identity hashing), so no rehash hazard exists.

### 10.7 Interaction with existing rules

- **C5**: `forEach` callbacks are non-escaping, like Q22's, and the
  trap flag is checked after every callback return.
- **Mutation during traversal — the fixed-bound rule.** A traversal
  visits the entries present when it started: an entry appended after
  it began is **not** visited, and a removal shortens it. *(Written out
  2026-07-27. The rule was implemented and relied on but never stated
  here, and §14.3 cited this section for it — a citation to text that
  did not exist. `for…of` fuses into this traversal, so it inherits the
  rule rather than defining a second one.)*
- **Invariant 2**: `clear()` and `Context.free` free eagerly;
  `Context.collect()` reclaims an unreachable container **and the keys/values
  it uniquely held** — the container's storage must be scannable by
  the collector (the P2/P4.3 root-range machinery), on both tiers.
- **Hot reload** (compiler block §8.2): `Map`/`Set` are declarations
  only through their type arguments; a `Map<K, V>` whose `K`/`V`
  layout changes is a declaration-hash change and so restarts, which
  is already the rule.

### 10.8 Corpus and gate (pre-registered)

Accept entries (continue the `aNN` numbering): a map battery
(`set`/`get`/`getOr`/`has`/`delete`/`size`/`clear`, integer and string
keys, a value-class value); an **insertion-order** entry pinning
insert / overwrite-keeps-position / delete / re-insert-appends; a set
battery; a reference-class-key entry proving identity semantics (two
equal-shaped instances are distinct keys); and a `forEach` entry
exercising the trap path. Rejects: an `f16` key, a `T[]` key, a
`@ValueType` key, `get` on a scalar-valued `Map`, an iterator-protocol
member, and `new Map([[k, v]])` — each S014 at a pinned position.

Gate: standing gate byte-exact on both tiers including the new
entries; `tsc` zero errors, unchanged config; iteration order pinned
by golden; the collector reclaims a dropped container (observable via
a `Context.collect()` entry that then still prints correctly); a trapping
`forEach` callback reports an identical tuple across tiers; rejects at
pinned S014 positions; benchmarks — no ship-row regression.

### 10.9 `new Map(otherMap)` (2026-09-27)

Origin: the ES2022 gap inventory, batch 5; `compiler.md` §103.5 item 3
left it open as "the same class as 103.1's `Set` form".

`new Map<K, V>(source: Map<K, V>)` and `new Map(source)` return a fresh
`Map<K, V>` with the entries of `source` in its insertion order. The
copy is shallow: a reference-class value is the same object in both
maps. Later changes to either map do not reach the other. `K` and `V`
keep every rule of §10.1 and §10.2. The lowering follows `compiler.md`
§103.1 rule 4: one instruction, the traversal in the runtime behind
the one insert path that `set` uses, no iterator object on any tier.
Every other `new Map(source)` stays rejected.

Measured on `node` v24.18.0: `new Map(m)` of `{a:1, b:2}`, then
`n.set("c", 3)` and `m.delete("a")`, gives `n` keys `a,b,c`, `m` keys
`b`, `n.size` 3, `n === m` false; a reference value is `===` in both.
`tsc` 5.9.2 accepts `new Map(m)` and `new Map<string, i32>(m)`.

Corpus: `a269-array-of-and-map-copy`, `js-comparable` against `node`.

## 11. P12 — `Number` statics, `parseInt`/`parseFloat`, `toFixed` (Q25)

No new machinery: these extend the ambient-namespace and member
surfaces P9/P10 already built. §0's rules apply unchanged.

### 11.1 `Number` statics

Constants (folded to `f64` literals at check time, like `Math`'s):
`MAX_SAFE_INTEGER`, `MIN_SAFE_INTEGER`, `EPSILON`, `MAX_VALUE`,
`MIN_VALUE`, `POSITIVE_INFINITY`, `NEGATIVE_INFINITY`, `NaN`.

Predicates, all `(value: f64): boolean` with ECMA semantics:
`Number.isNaN`, `Number.isFinite`, `Number.isInteger`,
`Number.isSafeInteger`.

The **global** `isNaN`/`isFinite` are rejected (S014): they coerce
their argument, and coercion is not in this language. `Number.*` is
the spelling.
*(Amended 2026-10-28 by `compiler.md` §204: `tsc` accepts only a
number argument, so the global forms are `Number.isNaN` and
`Number.isFinite`.)*

`MAX_SAFE_INTEGER` describes `f64` integer precision and stays
meaningful as such; it is **not** a bound on `i64`/`u64`, which are
exact 64-bit (C3). A comment in the corpus entry says so, because the
name invites the opposite reading.

### 11.2 The failure channel — why `NaN` here and not elsewhere

Parsing is the first accepted operation whose failure is **data, not a
programmer error**: a config string or a save file may legitimately not
be a number, and the program must be able to carry on. So the trap
model (C6) is wrong here, and so is rejecting the operation.

`parseInt`/`parseFloat` therefore return **`f64`, with `NaN` as the
failure value**, as ECMA defines (§0.4). This does not contradict the
two earlier sentinel rejections, and the difference is the point:

- **Q20 rejected Invalid-Date** because `Date` erases to `i64`, which
  has no NaN — the sentinel would have had to be a magic in-range
  integer, indistinguishable from a real time.
- **Q24 rejected a zeroed `get` miss** because zero is a legitimate
  stored value, so the sentinel collides with real data.
- Here the sentinel is `NaN` in `f64`, where it is **representable,
  outside the value domain of any successful parse, and checkable**
  with `Number.isNaN`. No real result can be mistaken for it.

`parseInt` returns `f64` rather than a sized integer for exactly this
reason: no integer type can carry the failure. The program checks and
then converts (`as i32`), which is the language's existing explicit
conversion rule (C3), not a special case.

### 11.3 `parseInt` / `parseFloat`

- `parseInt(s: string, radix: i32): f64` — **the radix is required.**
  ECMA's default is context-dependent (base 10, except a `0x` prefix
  means 16), and Q22 already rejected two lib forms whose meaning
  changes with arity (`reduce` without `init`, `sort` without a
  comparator) for the same reason. Accepted radixes are 2–36; anything
  else **traps** (it is a programmer error, not data). Otherwise ECMA:
  leading whitespace skipped, optional sign, longest valid prefix
  consumed, `NaN` when no digits are consumed.
- `parseFloat(s: string): f64` — ECMA: leading whitespace skipped,
  longest valid prefix consumed (`"1.5abc"` → `1.5`), `Infinity`
  recognized, `NaN` when no prefix parses.

Prefix parsing is kept rather than tightened: it is what ECMA
specifies and what `tsc` types, and §0.4 makes ECMA the default. A
program that wants strictness checks the string first.

### 11.4 `toFixed`

`toFixed(digits: i32): string` on `f32`/`f64`. `digits` is 0–100;
outside that range **traps** (programmer error). Fixed-decimal output
deliberately differs from Q14's shortest-round-trip — that is the
point of asking for it — so Q14 is unchanged and this is the only
place a numeric string is not shortest-round-trip.

Pinned by golden, because these are exactly where implementations
disagree: half-way cases (ECMA specifies "let n be an integer for
which n / 10^f - x is as close to zero as possible; if there are two
such n, pick the larger" — so `(1.005).toFixed(2)` is `"1.00"`,
because the stored double is below the decimal 1.005), negative zero,
values ≥ 1e21 (ECMA falls back to `ToString`, i.e. the Q14 form — which
since the 2026-07-25 Q14 correction uses ECMA's exponent thresholds, so
`(1e21).toFixed(2)` is `"1e+21"`, matching node),
`NaN` → `"NaN"`, `±Infinity` → `"Infinity"`/`"-Infinity"`, and a
negative value's sign placement.

One implementation behind an opaque `subscript_rt_num_*` symbol on both
tiers (§0.2) — never the host libc's `snprintf("%.*f")`, whose
rounding is platform-dependent.

### 11.4a `toFixed()` and the global `Infinity` (2026-09-27)

Origin: the ES2022 gap inventory, batch 3.

1. `toFixed()` with no argument is `toFixed(0)`: the JavaScript default
   is 0, so omitting it does not change the meaning, and Q26's arity
   rule does not apply. Measured on `node`: `(1.5).toFixed()` is `"2"`,
   `(2.5)` `"3"`, `(-1.5)` `"-2"`, `(0.5)` `"1"`, `(1e21)` `"1e+21"`,
   `(-0)` `"0"` — each equal to this language's `toFixed(0)`.
2. The global identifier `Infinity` is an `f64` constant, equal to
   `Number.POSITIVE_INFINITY`, as `NaN` already is. `-Infinity` is the
   negation.

Corpus: `a266-date-es2022-additions` holds these rows too.

### 11.5 `toString(radix)`, `toExponential`, `toPrecision`

Accepted on `f32`/`f64` (Q26, 2026-07-25). They were rejected in the
first revision of Q25 as "not in v1"; that was a scope statement, and
the owner's standing rule is that a JS API which is implementable at
realistic cost is implemented regardless of expected demand. Measured
cost: about 440 lines total, no external dependency, pure computation.

- `toString(radix: i32): string` — **the radix is required**, for the
  reason §11.3 gives for `parseInt`: an arity that changes meaning is
  what Q22 rejected in `reduce` and `sort`. Radix 2–36; anything else
  **traps**. Radix 10 must agree with Q14 exactly. The fractional part
  is converted too (`(1234.5678).toString(36)` is `"ya.kfv9yqdpm"`),
  which is the substantial part of the implementation. This closes a
  real asymmetry: `parseInt(s, 16)` could read hexadecimal but nothing
  could write it, and the Q14 template form is base 10 only.
- `toExponential(digits?: i32): string` — `digits` 0–100, else traps.
  Omitted `digits` uses as many digits as needed to represent the
  value uniquely.
- `toPrecision(digits: i32): string` — `digits` 1–100, else traps.
  Note the argument is **required** here, unlike JS, where the
  no-argument form is `ToString` — the same arity rule again.

With `digits` given, the decimal exponent and the digits of
`toExponential` and `toPrecision` come from the exact value of the
double, not from its shortest text (`compiler.md` §408).

`NaN` and `±Infinity` format as in §11.4 for all three.

One implementation behind `subscript_rt_num_*` on both tiers (§0.2), never
libc. §11.4's reason (platform-dependent rounding) applies, and there
is a second: **C's `%e` pads the exponent to two digits where ECMA does
not** — node gives `(0).toExponential(2)` as `0.00e+0`, `printf` gives
`0.00e+00`.

### 11.6 Rejected (S014, naming Q25)

`Number.parseInt(s, radix)` and `Number.parseFloat(s)` are **accepted**
(Q27) with the §11.3 signatures, radix still required. They were
rejected under a one-spelling rule; measured on node, they are the same
function objects as the globals (`Number.parseInt === parseInt`), and a
second spelling is not grounds for rejection.

`Number` as a constructor or a coercing call (`Number(x)`) — this
**coerces**, which is the
unsoundness the language exists to reject; adding them would import it,
so neither the Q26 nor the Q27 rule reaches it. The global
`isNaN`/`isFinite` are the `Number` forms (`compiler.md` §204). `toLocaleString`
(needs locale data; `js-alignment-audit.md` records that Boa needs the
same thing, so this is a missing prerequisite, not a cost question).

### 11.7 Corpus and gate (pre-registered)

Accept (continue the `aNN` numbering): a `Number` statics and
predicates battery (including the `MAX_SAFE_INTEGER` ≠ `i64`-bound
comment); a parse battery (success, prefix parse, whitespace, sign,
each radix boundary 2/16/36, `NaN` failure checked with
`Number.isNaN`, then `as i32` conversion of a success); a `toFixed`
battery covering every §11.4 pinned case; and a §11.5 battery —
`toString` at radix 2/8/16/36 over integral and **fractional** values,
negative values, `NaN`/`±Infinity`, radix 10 shown equal to the Q14
template form; `toExponential` with and without `digits`, including
the unpadded-exponent case `(0).toExponential(2)`; `toPrecision`
across the fixed/exponential switchover; and `Math.clz32` at `0`, `1`,
`2^31` and an all-ones input. Rejects: `Number(x)`,
a `parseInt` without a radix, a `toString` without a radix, and a
`toPrecision` without `digits` —
each S014 at a pinned position; plus a radix-out-of-range trap and a
`digits`-out-of-range trap, whose tuples must be identical across
tiers.

Gate: standing gate byte-exact on both tiers including the new
entries; `tsc` zero errors, unchanged config; the `toFixed` and parse
goldens hand-derived from ECMA and cross-checked against node, with
any divergence recorded in Q25 rather than absorbed; trap tuples
identical across tiers; rejects at pinned S014 positions; benchmarks —
no ship-row regression.

## 12. P18 — the Q27 sweep groups: corpus and gate (pre-registered)

**Status: complete — six stages, all implemented 2026-07-26.**
`docs/generated/api-reference.md` and this contract now agree; where
they ever differ, §17.1 makes the generated document the present
tense.

Q27 spans five sections, so its corpus is registered here rather than
split across them. Staged in the order below; each stage is a Phase
Review boundary. **Correction (2026-07-26):** this paragraph said the
last stage touches the checker and the first four do not, and it
counted five stages where there are six. That is
wrong — every stage extends the checker's accepted-member tables and
its fixed-arity checking. What is unique to stage 5 is that it needs
**new arity machinery**, a callback being accepted at two arities;
the others only add entries to machinery that already exists.

**Stage 1 — `Math` and `Number` (no new machinery).** `imul`, `fround`,
`Number.parseInt`/`parseFloat`. Accept: an entry pinning `imul`'s
wrapping at the `i32` boundary, `fround`'s rounding
(`Math.fround(1.1)` is `1.100000023841858`), and the two `Number`
statics agreeing with the globals on the same inputs. The existing
`r15`/`r17` reject entries for `imul`/`fround` must be **removed or
repurposed** — they now assert the opposite of the contract.

**Stage 2 — `String`.** Accept: `substring` with a reversed pair and
negative arguments shown differing from `slice` on the same inputs
(this is the entry that proves it is not a duplicate); `substr` with a
negative start and a non-positive length; `charAt` in range, out of
range (`""`), and on a multi-byte code point; `codePointAt` on ASCII
and on a multi-byte code point; `concat`; `startsWith`/`endsWith` with
a position. `$` substitution: `$$`, `$&`, `` $` ``, `$'`, and `$1`
shown **literal**. Traps, tuple-identical across tiers: `charAt` and
`codePointAt` off a UTF-8 boundary, `codePointAt` out of range.

**Stage 3 — `Array`, no new arity machinery.** Accept:
`reduceRight` right-to-left order pinned (a non-commutative fold, so
the direction is observable); `splice` returning the removed elements
and mutating in place; `unshift` returning the new length; `shift`;
`copyWithin` with negative arguments. Traps: `shift` on an empty
array. The existing `r32-array-splice` reject entry must be removed or
repurposed. Rejects to add: the variadic `splice` insert form and
multi-argument `unshift`, each S014 naming variadic parameters as the
missing prerequisite — otherwise a reader cannot tell a subset from an
oversight.

**Stage 4 — `Map`/`Set`.** Accept: `Map.groupBy` over an array with a
`string` key, showing group order and membership; each of the four
set-algebra operations with **result order pinned**, and the three
predicates. Reject: `Object.groupBy`, and a set operation given a
non-`Set` argument.

**Stage 5 — the callback index parameter (new arity machinery).**
Accept: `forEach`, `map`, `filter`, `some`, `every` and `findIndex`
each called with both arities, and `reduce`/`reduceRight` with the
index. **`sort` is not in this list** *(corrected 2026-07-26: it was,
and that was wrong — JS gives a comparator no index, verified on node:
`arguments.length` is 2 and the third argument is `undefined`)*. Reject: the three-parameter `(v, i, arr)` form, S014
naming C5 — this is the narrowing most likely to be read as an
oversight, so its reject entry carries the reason.

**Stage 6 — the `every` family on `FixedArray<T, N>`.** *(Added
2026-07-26. It belonged in the original staging: §9 and Q27 both list
it among the thirteen reinstated groups, but no stage registered a
corpus for it, so the pre-registered gate could not catch its absence.
The P18 Phase Review did.)* All eight closure-taking members —
`forEach`, `map`, `filter`, `some`, `every`, `findIndex`, `reduce`,
`reduceRight` — at **both arities**, as on `T[]`.

Return types follow from `FixedArray` being a fixed-length in-place C
array rather than from copying `T[]`'s: `forEach` is `void`,
`some`/`every` are `boolean`, `findIndex` is `i32`, `reduce`/
`reduceRight` are `U`, **`map` returns `U[]`** because the element
type may change, and **`filter` returns `T[]`** because the result
length is not known at compile time. No member had to be left out, so
this stage adds no rejection.

Accept: an entry covering every member at both arities with each
index observable in the output.

Gate: standing differential gate byte-exact on both tiers for every new
entry; `tsc` zero errors, unchanged config; every accept golden
generated from node v24.18.0 and `cmp`-verified, with any divergence
recorded in Q27 rather than absorbed — the `substring`-versus-`slice`
and `$1`-stays-literal lines exist to be checked against node, not
assumed; trap tuples identical across tiers; rejects at pinned S014
positions; benchmarks — no ship-row regression.

**Correction (2026-07-26): this section originally required that no
pre-existing `.expected` move, "since Q27 adds surface and changes
none". That was wrong.** Q27 does change accepted behaviour in one
place: `$` substitution in `replace`/`replaceAll` closes a divergence
Q21 had recorded, so `a43`'s `repdollar` line necessarily moved from
`x=$&` to `x=1`. The rule that matters is the `compiler.md` §2
golden-change procedure — a moved golden must cite the language rule
defining the new bytes and land in the phase tracking file — not a
blanket prohibition. The implementer reported the movement rather than
weakening the corpus to preserve the old bytes, which is the required
behaviour; `a43`'s source assertion is unchanged and only its comment
was updated.

## 13. P13 — `JSON` (Q28)

### 13.1 No RTTI is needed, and why

The roadmap (§7) listed P13's new machinery as "typed serialization
over layout descriptors (RTTI)". **That premise does not hold.** The
language has no inheritance — a value class rejects `extends` (S006,
C2) and a reference class rejects it too (S100, "class inheritance is
not in the decided surface") — no `any`, and no heterogeneous
container: C7 admits `Ref | null` as the only union. Therefore **every
value's static type is its dynamic type**, and a serializer can be
specialized at the call site from the checked type alone.

That is machinery the language already has: generic functions and
generic value classes monomorphize at check time (`a12`),
`Array.map`'s `U` is inferred from a closure return (Q22), and
`Map`/`Set` are generic reference classes monomorphized on first use
(Q24). `JSON` adds no new mechanism — it adds two intrinsics that
monomorphize.

### 13.2 `stringify`

`JSON.stringify<T>(value: T): string`. `tsc` types the lib member as
taking `any`, so any call this compiler accepts is `tsc`-clean; this
compiler requires `T` to be a **serializable type** and emits a
serializer for it.

Serializable: the sized numerics, `boolean`, `string`, `Date`, `T[]`,
`FixedArray<T, N>`, `@ValueType` value classes, reference classes, and
`Ref | null`. `V | null` of a source value class `V` is serializable
too (compiler §427). A string-literal alias and its nullable form are
serializable and deserializable (compiler §432). Rejected (S014): `object` (boundary-opaque — it has no
type to serialize), function types, `Map`/`Set`, and `f16`.

- **`Map`/`Set` are rejected rather than serialized.** JS gives `{}`
  for both, because neither has enumerable own properties — a silently
  empty result for a container the program filled. Serializing them as
  an object or an array instead would be a divergence invented here.
  A program that wants either in JSON converts it explicitly.
- **`f16`** follows Q23: storage-only, no arithmetic domain.

Field order is **declaration order**. JS sorts integer-like keys
numerically ahead of insertion order; this language's field names are
identifiers (the checker rejects computed and non-identifier field
names), so no integer-like key can arise and the rule never applies.

Numbers use Q14 — shortest round-trip and ECMA's exponent thresholds —
which is what `JSON.stringify` already does for finite values.

`Date` serializes as its `toISOString()` string, matching JS.

#### 13.2a String escaping — measured, not assumed

*(Corrected 2026-07-26. §13.5 originally pre-registered "control
characters as `\u00XX`", which was wrong twice over: it missed the
five short escapes, and the hex is lowercase. The P13 stage-1
implementer measured it. The pattern is the one the P18 review already
recorded — a pre-registration is not a measurement.)*

Measured on node v24.18.0 and matched here:

- `"` → `\"`, `\` → `\\`
- **Five short escapes**: U+0008 `\b`, U+0009 `\t`, U+000A `\n`,
  U+000C `\f`, U+000D `\r`
- Every other character in U+0000–U+001F → **lowercase** `\u00xx`
  (so U+000B is `\u000b`, not `\u000B` and not `\v`)
- **Passed through unescaped**: `/`, U+007F, U+0080, U+2028, U+2029

Strings here are valid UTF-8 by construction (Q5), so an unpaired
UTF-16 surrogate cannot exist and JS's lone-surrogate escaping has no
analogue.

**Cycles.** A reference-class graph can cycle. Because the serializer
is monomorphized, the checker knows statically whether `T`'s field
graph can reach a reference class from itself. If it cannot, the
emitted serializer carries **no tracking at all**. If it can, it
carries a visited set and **traps** on a revisit, where JS throws
`TypeError` (C6: no exceptions).

### 13.3 The number-loss decision (owner, 2026-07-26)

**`NaN` and `±Infinity` trap.** JS writes them as `null`, which is a
silent loss of information: the value that comes back is `0`, not the
value that went in, and nothing reports it. That is the class Q20
rejected for Invalid-Date and Q24 rejected for a zeroed `get` miss —
this is the same rule applied a third time, not a new one.

**`-0` serializes as `0`**, as JS does. Q14's interpolation spells it
`0` as well, under `compiler.md` §95.2, so the two agree. *(Revised
2026-09-09. This section held the reason §95.2 retired: that `${…}` is
the only general-purpose number-to-string path, so losing the sign
there discards information the program cannot otherwise see. Measured,
the program reads the sign three other ways: `1.0 / x`,
`Math.f32ToBits`, and `Math.atan2(x, -1.0)`.)*

### 13.4 `parse` — the failure channel (owner, 2026-07-26)

*(Superseded for the failure channel 2026-09-26 by `compiler.md`
§115.7: `JSON.parse<T>` returns `T` and raises `SyntaxError` or
`TypeError`. `JsonResult<T>` and `TrapKind::JsonResultValue` retire.
The target rules, the depth limit, and the numeric rules below stay.
The text below that describes `JsonResult` is history.)*

`JSON.parse<T>(text: string): JsonResult<T>`.

`JsonResult<T>` is an ambient **generic reference class**, the same
machinery `Map`/`Set` use (Q24), with `ok: boolean` and `value: T`.
The caller owns it and releases it with `Context.free` (Q6).

The alternative — trapping — was rejected because it contradicts the
reasoning Q25 already committed to: **a parse failure is *data*, not a
programmer error**, which is precisely why `parseInt`/`parseFloat` are
allowed `NaN` as a sentinel where Q20 and Q24 were not. JSON reaching
a script has usually crossed the host boundary as a save file, a
config, or a message, and a malformed one must be reportable rather
than stopping the Context. The cost, stated rather than hidden: one
heap allocation per parse, and a caller obligation to release it.

A `@ValueType` result — `a18`'s `DivisionResult` shape — was rejected for
a different reason: C2's value-class field whitelist excludes `string`,
reference-class and nullable fields, so `value: T` would not typecheck
for most `T`. Extending that whitelist is a type-system change and is
**not** a prerequisite here; it stays C2's open item.

`ok` is `false` for malformed JSON **and** for well-formed JSON that
does not match `T` — a missing field, a wrong type, an array of the
wrong element type. The contract does not promise a partial parse.

**Reading `value` when `ok` is `false` traps** (owner decision
2026-07-26; `TrapKind::JsonResultValue`, rule `json-result-value`,
position the `.value` member, identical on both tiers). *(This entry
previously said `value` "is zero-initialized and must not be read".
That was prose where a checker was needed, and the P13 Phase Review
measured what it cost: `JSON.parse<i32>("nope")` gave `ok=false
value=0`, byte-identical to a successful parse of `0`, and for a
reference-class `T` the read **segfaulted** on both tiers rather than
trapping. It was the very pattern §10.5 rejected — "returning a zeroed
`V` on a miss is silently wrong for a program that stores zero as a
real value" — adopted here and mitigated only by a sentence.)*

The trap does not contradict this section's failure-as-data decision:
it fires on a **programmer error**, reading a result without checking
it, not on the data. `if (r.ok) { … r.value … }` is unaffected and the
checked path costs one branch.

**Input nesting is limited to `MAX_JSON_DEPTH = 128`.** Deeper input is
an ordinary malformed document — `ok = false`, no trap. *(Added
2026-07-26. The Phase Review found the parser was unbounded recursive
descent over input depth: a 20 000-deep document overflowed the stack
and **aborted the host process**, with no trap, no `ok = false` and no
report. That is the opposite of what this section chose failure-as-data
for, and a hard abort in library code reached from data.)* The
serializer recurses per value depth as well, so a sufficiently deep
script-authored graph can still exhaust the stack; that input is
script-authored rather than host data, so invariant 6 covers it, and it
is recorded as open rather than fixed.

Measured on node v24.18.0, and matched here: a **duplicate key takes
the last occurrence**; `-0` parses to `-0`; integers beyond `2^53`
lose precision to `f64`; and `1e400` parses to `Infinity` — which,
under §13.3, means a document containing it **fails to parse into any
`f32`/`f64` field** rather than silently yielding an infinity.

`JSON.parse` requires a target type. A call whose result has no
contextual type is S014: the checker has nothing to monomorphize.

**Integer targets are parsed from the number's text, not through
`f64`.** *(Added 2026-07-26 — the stage-2 implementation routed every
JSON number through `f64` before consulting the target type, so
`JSON.parse<i64>("9007199254740993")` returned `…92` with `ok = true`.
The orchestrator's review caught it.)* For an `i8`…`u64` target the
text is converted directly and exactly; `ok` is `false` if it is not
an integer or does not fit. `f32`/`f64` targets keep the `f64` path,
where inexactness is the type's, not the parser's:
`JSON.parse<f64>("9007199254740993")` yielding `…92` is correct and
`JSON.parse<i64>` of the same text yielding `…92` was not.

Two further `ok = false` rules, both measured against node v24.18.0 and
both distinct from the `1e400` case above:

- `JSON.parse<string>` of a **lone surrogate** (`"\ud800"`) fails. Node
  yields a one-code-unit string; there is no representable value here
  (Q5), so failure is the only honest answer. §13.2a records that
  `stringify` has no analogue for this; the parse side is this rule.
- `JSON.parse<f32>("1e39")` fails: **finite in `f64`, overflowing
  `f32`**. The target's width decides, not `f64`'s.

**`Date` is rejected as a `parse` target (S014)**, while staying
accepted for `stringify`. A `Date` serializes to an untagged ISO
string, which no parser can tell from a `string` field holding the
same text, so the target is **unreachable by construction** — every
call would return `ok = false`. That is the shape Q24 originally had
with a literal `NaN` `Map` key, insertable and never retrievable, and
which Q24 rejected at compile time for that reason.

#### 13.4a What round-trips, and what cannot

*(Corrected 2026-07-26. §13.5 pre-registered "a round-trip entry
(`parse(stringify(x))` equal to `x`)", which is too broad — two
families cannot satisfy it, and the contract asserted they could.)*

`parse(stringify(x)) === x` holds for every serializable family
**except**:

- **`-0`**, because §13.3 has `stringify` emit `0`. The sign is lost
  in serialization, not in parsing, and this is the decision §13.3
  made deliberately.
- **`Date`**, which is not a `parse` target at all, per the rule
  above.

The round-trip corpus entry covers the families that do round-trip and
shows `-0` returning as `0` rather than omitting the case.

### 13.5 Corpus and gate (pre-registered)

Accept (continue `aNN`): a `stringify` battery over each serializable
kind — scalars, `string` with the escape set (§13.2a), `boolean`,
`Date`, nested `T[]`,
`FixedArray`, a `@ValueType`, a reference class, and `Ref | null` with
both a value and `null` — with the golden generated from node and
`cmp`-verified; a round-trip entry (§13.4a); a `parse` battery
covering success, malformed input, a type-mismatched document, a
duplicate key, and `-0`.

Reject: `stringify` of a `Map`, a `Set`, an `object` and a function
type; a `parse` with no contextual type — each S014 at a pinned
position. Traps, tuple-identical across tiers: `stringify` of `NaN`,
of `Infinity`, and of a cyclic reference-class graph.

Gate: standing differential gate byte-exact on both tiers; `tsc` zero
errors, unchanged config; every `stringify` golden generated from node
v24.18.0 and `cmp`-verified, with any divergence recorded in Q28
rather than absorbed — **`NaN`/`Infinity` are the recorded
divergences and their corpus entries are traps, not goldens**; trap
tuples identical across tiers; rejects at pinned S014 positions;
benchmarks — no ship-row regression.

**Pre-registration caveat, from the P18 review:** the claims above
about node's behaviour were measured, but the claims about what *this*
implementation will do are provisional until an implementation
exercises them. A pre-registration is not evidence.

## 14. P22 — `for…of`, container iteration, array-literal spread (Q30)

### 14.1 What `for…of` accepts

*(Added 2026-09-11 by `compiler.md` §107.1.)* The loop **binding** can
be an array pattern when the element type is `T[]` or
`FixedArray<T, N>`, and a named-field pattern when it is a class. A
bare `Map` stays out by §104.1, so `for (const [k, v] of map)` is
rejected there, before any pattern rule runs.


`for (const x of e)` where `e` has one of these types, and **nothing
else** — §14.2 explains why the list cannot be opened up:

| `e` | binds | order |
|---|---|---|
| `T[]` | `T` | index order |
| `FixedArray<T, N>` | `T` | index order |
| `Map<K, V>` | **rejected** — `compiler.md` §104.1 | — |
| `Set<K>` | `K` | insertion (Q24) |
| `string` | `string`, one **code point** per step | byte order |
| `Generator<T>` | `T` | the coroutine's |

`map.keys()`, `map.values()`, `set.values()` and the array `keys()`/
`values()` are accepted **only as the direct subject of a `for…of`**.
Anywhere else they are S014.

`entries()` is **rejected everywhere**, including in `for…of`: it
yields a pair, and the language has no tuple type. This is the same
gap that keeps `new Map([[k, v]])` out, not an iterator decision.

**Both rules read the receiver type.** *(Added 2026-09-10 by
`compiler.md` §103.2.)* They apply when the receiver is `T[]`,
`FixedArray<T, N>`, `Map<K, V>`, or `Set<K>`. On any other receiver
`keys`, `values`, and `entries` are ordinary member names, and the
ordinary member rules decide them. A user class with a method
`each(): Generator<i32>` already runs on both tiers; the same class
with that method named `values()` was rejected, and the name is not
the language's to reserve.

**A bare `Map` is rejected in both positions** *(added 2026-09-10 by
`compiler.md` §104.1)*. This row bound `K`. TypeScript defines a `Map`
as `Iterable<[K, V]>` and binds a pair, so an accepted program failed
the `tsc` gate and invariant 5 with it. Use `m.keys()` or `m.values()`
as the subject. §104.2 holds the replacement for the spread and the
capability it retires.

**`string` iterates code points, not bytes** — the one place the
language's byte-measure convention (Q5) does not carry over, because
JS's `for…of` over a string yields code points and a byte-yielding
version would silently produce different characters rather than
different indices. `length`, `slice` and `charCodeAt` keep their byte
meaning.

### 14.2 The list is closed, and invariant 5 closes it

A user class cannot be made iterable. JS binds iteration through
`Symbol.iterator`; `Symbol` is a permanent stdlib non-goal (§7). Any
substitute — an `iterator()` method, a decorator, a marker interface —
leaves the class **not iterable under stock `tsc`**, so
`for (const x of mine)` fails the `tsc` gate and invariant 5 is broken.

So the closed list is not a v1 scope decision to revisit later. It
follows from the syntax choice, and reopening it would mean either
adopting `Symbol` or giving up `tsc` acceptance.

### 14.3 Fusion — no iterator object, on either tier

`for…of` **lowers to an index loop over the container's own storage**.
No iterator object is created, on either tier.

*(This section was headed "the loop allocates nothing" and P24 made
that heading false. The **iterator** costs nothing, which is the claim
this section is about and which is unchanged. The **element** is a
separate question with one exception: iterating a string yields one
string per step, and since `compiler.md` §22.1 an **astral** scalar
allocates its bytes the first time a Context sees it — bounded by
distinct astral scalars used, not by iterations. BMP scalars, which is
all ordinary text, still allocate nothing. See §14.3a.)*

#### 14.3a String iteration and the astral bound

`for…of` over a string yields one string per Unicode scalar.

- **BMP scalars (`< 0x10000`) allocate nothing**, on either tier. They
  are handed out as tagged handles borrowing from a 262,144-byte static
  table.
- **Astral scalars are interned per Context.** The first `😀` a Context
  sees allocates its bytes; every later `😀` returns the same handle. A
  loop over a repeated astral scalar allocates **once**.
- **The intern map is Context-owned and is never swept**, like §15.5a's
  compiled-pattern cache: no program reference reaches it, so a sweep
  would free bytes a live handle still points at. It grows with the
  number of **distinct astral scalars the program ever iterates** — at
  most 1,048,576 entries, and in any real program a handful.

This replaced a `[u32; 0x110000]` static that gave every scalar a
static address at a cost of **4.19 MB in every shipped binary**
(`compiler.md` §22.1).

This is why §14.1 restricts `keys()`/`values()` to the `for…of`
subject position. Fusing removes the object instead of introducing a
rule about it.

**Two things are missing, and the memory model is not one of them.**
*(Corrected 2026-09-10 by `compiler.md` §103.3.)* A held view needs a
**language type**: stock `tsc` names it `IterableIterator<T>` and
accepts that spelling, and the language answers S016 for the name. It
also needs an **owner**: `compiler.md` §70 landed a reference-counted
handle on 2026-08-27, and §70.1 decision 1 keeps it on coroutine frame
handles until evidence arrives for the general form.

This paragraph read "the first escaping temporary in the language, and
a memory-model change (invariant 2) rather than a syntax addition".
That is false, and it was already false when it was written:
`Generator<T>` is a stateful value that a program returns from a
function and stores in a class field, on both tiers. C5 keeps
**callbacks** non-escaping; it never governed generator frames.

Cost is therefore the same as the `forEach` Q24 made the traversal, and
`a<NN>` pins that the two spellings produce identical output.

`Generator<T>` is the exception and is not new: C8 already contracts it
as a value with `.next()`, frame-allocated by the coroutine machinery.
A `for…of` over one drives that existing protocol.

**Mutation during iteration** inherits §10.7's rule by construction,
since the fused loop *is* the `forEach` traversal: appends after entry
do not extend the visit, removals shorten it.

### 14.4 Spread

Accepted in an **array literal**: `[...xs]`, `[0, ...xs]`,
`[...xs, ...ys]`. The result is a fresh `T[]`; element types must
match the literal's element type as they already must.

**`f(...xs)` is rejected** (S014): it needs variadic parameters, which
the language does not have — the same missing prerequisite that keeps
`Math.max` at two arguments (Q19). The diagnostic says so, rather than
naming spread, because the spread is not the part that is missing.

Spreadable operands are §14.1's list minus `Generator<T>` and minus a
bare `Map<K, V>`: a generator is single-use and spreading it would
consume it, which reads as a value expression while being a mutation,
and a bare `Map` binds an element `tsc` types differently
(`compiler.md` §104.1).

### 14.5 Corpus and gate (pre-registered)

Accept: a `for…of` battery over every §14.1 row, with the loop body
observing the bound value so the order is pinned, including a `string`
entry whose text is **not** ASCII so code-point stepping is
distinguishable from byte stepping; `keys()`/`values()` in subject
position on `Map`, `Set` and `T[]`; a `Generator<T>` driven by `for…of`
and, separately, by hand with `.next()`, printing the same sequence; an
entry showing `for…of` and `forEach` producing byte-identical output on
the same container; a mutation-during-iteration entry matching §10.7;
and a spread battery — `[...xs]`, prefix/suffix elements, two spreads,
spread of a `Set`/`string`.

Reject: `for…of` over a user class, over `object`, over a number;
**over a bare `Map`, and a bare `Map` as a spread operand**
(`compiler.md` §104.1, added 2026-09-10);
`entries()` anywhere; `keys()` assigned to a variable, returned, or
passed as an argument; `f(...xs)`; `new Map([[k, v]])`. Each S014 at a
pinned position, and the variadic and tuple rejections must **name the
missing prerequisite** rather than the surface form — §12's rule, for
the same reason.

Gate: standing differential gate byte-exact on both tiers; `tsc` zero
errors, unchanged config — **every accept entry must type-check under
stock `tsc`, which is what makes §14.2's argument checkable rather than
asserted**; goldens generated from the dev tier; trap tuples identical
across tiers; rejects at pinned S014 positions; and **no allocation
attributable to a `for…of`**, verified through
`subscript_rt_ctx_live_allocations` (§18.2d) before and after a loop over a
populated container.

## 15. P23 — regular expressions (Q31)

### 15.1 The evidence the reversal required

`RegExp` was a permanent non-goal. Reversing it needs evidence, as the
`Map`/`Set` reversal did (§7). Both constraints
`js-api-sweep.md` recorded as unchecked were checked, and both resolve
in favour of adoption:

- **Encoding: the problem does not exist.** `regress` matches **UTF-8
  natively and returns byte offsets** — exactly Q5's index domain, with
  no conversion layer. The `utf16` feature must stay **off**: it is
  documented as additive but `#[cfg]`s out the byte-prefix search and
  the literal optimizer *on the `&str` path too*, measured at **1.4×
  to 69× slower** on UTF-8 input. Boa enables it because Boa's strings
  are UTF-16; this language's are not.
- **Pathological patterns: bounded, at a measured cost.** `regress` has
  no budget at any version. The blowup is real but needs a **trailing
  mismatch**: `/(a+)+$/` against `"a".repeat(n)` alone matches
  immediately, while the same pattern with one non-matching character
  appended goes **4.0 ms at 17 bytes to 650 ms at 25**.

  *(Measured three times, on three trees, with three different answers
  — so the number below is the vendored tree's, and the earlier two are
  kept only to say why they are not cited. The feasibility
  investigation reported "no detectable overhead" on 0.10.4; a first
  patch, also on 0.10.4, reported 11–15%; the ported patch on the
  vendored tree reports the following.)*

  **Overhead on the vendored tree: 2–7%, and free on a literal.**
  *(A dated one-off, measured 2026-07-27 against the pinned commit,
  kept as one by decision — owner, 2026-07-27. Reproducing it needs a
  second build of unpatched `regress` at the same commit, which is
  machinery this project would maintain only to re-confirm a number
  nothing depends on. **Re-measure when the patch is ported to a new
  base**, which is the only event that can move it, and when a
  performance question actually turns on it.)* Control ratios between
  two unmodified builds run 0.950–1.009, so anything under about 5%
  overlaps build noise:

  | pattern | control B/A | patched/A | patched/B |
  |---|---:|---:|---:|
  | literal | 1.000 | 0.989 | 0.989 |
  | backreference | 0.950 | 0.995 | 1.047 |
  | multi-group | 0.960 | 1.016 | 1.059 |
  | lookahead | 0.954 | 1.019 | 1.069 |
  | character class | 0.983 | 1.036 | 1.054 |
  | alternation | 0.978 | 1.052 | 1.075 |
  | `\d+` | 1.009 | 1.069 | 1.060 |

  No pattern class regressed badly; the worst ratio measured is 1.075.

  **The bound binds, and tracks the budget rather than the input.**
  `(a+)+$` with a trailing mismatch, every call exhausting — verified
  independently by the orchestrator at **403–416 µs for budget 1e5
  across inputs of 25, 257 and 1025 bytes**. The `.*.*.*.*b` scan gap
  no longer scales either: 184/128/89 µs at 16/64/256 KiB.

  **What the budget does not cover, now quantified.** It bounds
  *backtracking work*, not wall-clock time, and two paths sit outside
  it:

  - the **prefix byte search** runs before the first charged dispatch,
    so `z.*!` over a 256 MiB haystack takes **4.18 ms even at budget
    1** — linear in input, and unavoidable in the sense that any match
    must at least look at the input;
  - a **long backreference** compares inside one charged instruction:
    at a 64 MiB capture, moving the mismatch to the end adds **49.7 ms
    within a single unit**.

  So the budget's guarantee is that a pathological pattern becomes
  **linear rather than exponential**, not that a call fits a frame. A
  host that feeds megabytes to a regex still needs to think about it.

  **Both stay uncharged, by decision** (owner, 2026-07-27). Charging
  the prefix search would move the fork further from its base for a
  bound the contract does not claim — the guarantee is the shape of the
  growth, and this text is the whole of what a host is owed. The
  behaviour is measured and stated; it is not an open item.

  The decision is unchanged by any of this — 2–7% against a 650 ms hang
  from a 25-byte string is not a close call — but the contract cites
  the tree it will ship, not the tree it first measured.

**The cost is charged per program, by the linker — and the size of
that charge was measured wrong twice.** *(Corrected 2026-07-27, second
time, after the feature was removed. The figures below replace a table
that reported **+5.12 MB** for regex and declared the feasibility
investigation's +537 KB "wrong by an order of magnitude". That verdict
is withdrawn: +537 KB was approximately right, and the 5.12 MB was an
artefact of comparing two differently-shaped programs.)*

arm64, ship-C, `-O2`, `-dead_strip`, stripped. Four linked programs,
each naming exactly which runtime entry points it reaches:

| program | linked | Δ vs. row above |
|---|---:|---:|
| `main` returning 0 | 16,824 B | — |
| + create a Context | 323,536 B | +306,712 B |
| + print a string | 4,814,904 B | **+4,491,368 B** |
| + call a regex | 5,447,032 B | **+632,128 B** |

Attributed by link map, the regex-calling program's bytes are
**`regress` 501,433 B** against **`subscript_runtime` 4,832,058 B**.

- **The regex engine costs ~500 KB of crate, ~632 KB linked** — the
  Unicode property and case-folding tables are real but are not
  megabytes. The earlier +5.12 MB compared *Context-only* against
  *Context + regex*, and regex reaches string construction, so the
  difference **charged regex for a table the measurement's baseline had
  simply not reached yet**. Against a baseline that prints — which is
  every real program — the charge is 632 KB.
- **A single 4,456,448-byte static in this project's own runtime was
  the largest thing in a shipped binary**, and it was not regex.
  `context::CODE_POINT_UTF8` was `[u32; 0x110000]` — every Unicode
  scalar's UTF-8 bytes at a stable address, so a scalar could be handed
  out as a tagged handle that `str_bytes` borrows from without
  allocating. Every program that touched a string paid it.

  **Its only consumer is `subscript_rt_str_iter_code_point`** — `for…of` over
  a string. *(Corrected 2026-07-27: this said `charAt`, as did the
  runtime's own doc comment. `charAt` calls `alloc_str` and always
  has.)* The astral range was the whole cost: scalars below `0x10000`
  need 262,144 B, the 1,048,576 above need the other 4.19 MB.

  **P24 removed the astral range** (`compiler.md` §22.1): the table is
  BMP-only at **262,144 B**, and astral scalars are interned per
  Context, bounded by distinct scalars used. Measured on the same
  matched pair, the print-and-no-regex baseline went **4,832,952 →
  605,992 B**. The figures in the table above are pre-P24 and are kept
  as the measurement that found the static; **a shipped binary today is
  4.19 MB smaller than every row of it.**
- **Both are still charged per program.** A program that never calls
  regex does not link `regress`; §15.2's argument for removing the
  feature is unaffected. *(That argument was once put as "the switch
  would have made 632 KB optional while 4.25 MB stayed mandatory and
  unmentioned". P24 removed the 4.25 MB, so the contrast is gone; the
  argument never depended on it — regex dead-strips per program either
  way.)*

### 15.2 Always enabled — the feature switch was removed

**Owner decision 2026-07-27: regex is unconditional.** There is no
Cargo feature and no build configuration in which the language differs.

*(This section first contracted an off-by-default `regex` feature,
argued from binary size. §15.1 measured that argument away: the linker
does not link `regress` into a program that never calls regex, so the
cost is charged per **program**, by dead-strip, and always was — the
feature switch was solving a problem that did not exist. It would also
have been a switch for the **smaller** of the two costs §15.1 found.)*

What removing it costs, stated rather than glossed: **every build now
fetches the fork**, including builds by people who never write a
regex. That is a real dependency on a personal fork, and the answer to
it is §15.6's upstreaming, not a feature flag.

What it buys is that there is **one language**. A feature would have
made *what the compiler accepts* depend on a build flag, which is not
a thing this project had anywhere, and which §15.2 had to work around
in three places:

- the generated API reference (`compiler.md` §17) would have needed
  per-configuration labelling;
- corpus entries would have run in only one configuration, weakening
  "the corpus is the executable definition" (CLAUDE.md principle 2);
- the differential gate would have run twice.

None of that is needed now. The checker has one answer, the corpus has
one meaning, and the gate runs once.

### 15.3 Surface — the allocation-free core only

Accepted:

- **`new RegExp(pattern: string, flags?: string)`** and the **literal
  form** `/pat/flags`. The literal costs one match arm — the compiler
  wraps `oxc` (§341; `swc` before), which already resolves the `/` ambiguity — and it lets
  the pattern be **validated at check time**, which is invariant 6. It
  removes §15.4's *compile* hazard for literals: a malformed or
  over-nested literal is a checker rejection rather than a runtime
  `Err`. It does **not** remove the budget hazard — a literal is
  matched at runtime like any other pattern and exhausts like any
  other.
- `re.test(s): boolean`, `re.source: string`, `re.flags: string`.
  `source` follows ECMA's `EscapeRegExpPattern`: it escapes a `/` that
  is **not inside a character class**, and leaves one that is. `/[/]/`
  has source `[/]`, not `[\/]` — verified against node. `flags` renders
  in the canonical order `dgimsuv`.
- `s.search(re): i32` — **byte offset**, −1 on no match
- `s.replace(re, repl)` / `s.replaceAll(re, repl)` — using **this
  language's own `$` substitution** (Q27), extended to `$1`–`$99` and
  `$<name>`. It cannot delegate to `regress::Regex::replace`, which
  diverges from ECMA in five ways measured against node (`$&`, `` $` ``,
  `$'` and `$<w>` are literal there; `${w}` and `$0` are not).
- `s.split(re): string[]` — with capture reinjection, which `regress`
  does not provide
- ambient `re.matchStart(g: i32): i32` / `re.matchEnd(g: i32): i32` —
  capture extents with **no new type and no allocation**, declared in
  the prelude the way `Map.getOr` and the ES2024 `Set` algebra already
  are, and verified `tsc`-clean

`test`, `search` and the capture extents return a scalar, so those
allocate nothing once the `RegExp` exists. *(Corrected 2026-07-27: this
section claimed every call was allocation-free, which is wrong —
`replace`/`replaceAll` allocate the result string and `split` allocates
the array and each element. They are Context allocations like any other
string result, not a new category, but the blanket claim was false.)*

**Rejected, and blocked by the language rather than by the engine** —
the diagnostics must say which:

- `exec` — returns an **array with named extra fields**, and the
  language has no such shape. *(Corrected 2026-09-10 by
  `compiler.md` §103.3: this bullet also said "and no tuple type".
  `RegExpExecArray` extends `Array<string>` with a required `index`
  and `input`, and its captures are variable-length, so no tuple is
  needed.)*
- `match` — the same missing result type. Stock `tsc` **accepts the
  call**; only the index read fails, because
  `RegExpMatchArray.index` is `index?: number`, so
  `const i: i32 = m.index` is `TS2322`. *(Corrected 2026-09-10 by
  `compiler.md` §103.3: this bullet said `match` "**fails stock
  `tsc` under `strict`**" and that "Invariant 5 excludes it, not a
  design choice". Measured with TypeScript 5.9.2:
  `const m = "hello".match(/l/);` alone is `tsc`-clean. Invariant 5
  narrows to the index read.)*
- `matchAll` — the same missing result type, and a fusion decision
  under Q30/§14.3 that stays open. §14.3 fuses an index loop over a
  container's own storage, and `matchAll` has none. Each step still
  yields an object. Its `index` is required, so the `match` index
  argument does not reach it.
- `lastIndex` with `g` — it exists to drive `exec`, whose result type
  the language does not have. *(Corrected 2026-09-10 by
  `compiler.md` §103.4: this bullet said "mutable state on a
  **value**". §15.5a makes a `RegExp` handle an ordinary Context
  allocation, and `matchStart`/`matchEnd` already expose that
  handle's match state. A `RegExp` is a handle.)*
- `m.groups` — an object with dynamic keys
- **the sticky flag `y`** — it steers matching by reading and writing
  `lastIndex`, which the line above rejects. The diagnostic names
  `lastIndex`, not `y`.

**One matching divergence from JS, beyond the offset domain.** Q5 puts
indices in UTF-8 bytes and §15.7 pins that. Separately, **without the
`u` flag this engine matches Unicode scalars where JS matches UTF-16
code units**, so `.`, `[^a]` and empty-match advance treat a non-BMP
character as one unit rather than two: `"😀".split(/(?:)/)` is
`["😀"]` here and `["\ud83d","\ude00"]` in node. With `u` set the two
agree. This follows from the string representation — this language's
strings are UTF-8 (§15.1) — and is not adjustable; recorded because
§15 previously documented only the offset divergence, and a corpus
entry with a non-BMP subject now pins it.

### 15.3a Flag accessors and `toString` (2026-09-27)

Origin: the ES2022 gap inventory, batch 2 (owner, 2026-09-27). Each
form is `tsc`-clean at the ES2022 lib (`tsc` 5.9.2) and was rejected
before this section.

1. `global`, `ignoreCase`, `multiline`, `dotAll`, `unicode`,
   `hasIndices`: `boolean`, true when the flag set holds `g`, `i`, `m`,
   `s`, `u`, `d`. They read the flags that `re.flags` renders.
2. `sticky`: `boolean`, always `false`, because the `y` flag is
   rejected (§15.3). The accessor reports the fact; it does not steer
   matching.
3. `toString(): string` is `"/" + source + "/" + flags`, with `source`
   and `flags` as §15.3 defines them.

`unicodeSets` (`v`) is ES2024 and absent from the ES2022 lib, so it is
not added.

Measured on `node` v24.18.0 (`String(re)`, then the seven accessors in
the order above with `sticky` before `hasIndices`, then `source`):

| Pattern | `toString()` | g i m s u y d | `source` |
|---|---|---|---|
| `/a/` | `/a/` | f f f f f f f | `a` |
| `/a/gimsu` | `/a/gimsu` | t t t t t f f | `a` |
| `/a/d` | `/a/d` | f f f f f f t | `a` |
| `new RegExp("a/b")` | `/a\/b/` | f f f f f f f | `a\/b` |
| `new RegExp("")` | `/(?:)/` | f f f f f f f | `(?:)` |
| `/[/]/` | `/[/]/` | f f f f f f f | `[/]` |

Corpus: `a265-regexp-flag-accessors`, `js-comparable` against `node`.

### 15.4 The failure channels

Regex has **two** trap kinds, not one. *(The second was added to the
register by the P23 Phase Review, which found it shipped with no corpus
entry, no unit test and no line in this contract — five reachable paths,
all behaving correctly and identically across tiers, none of them
gated.)*

- **`regex-error` — the pattern or the call is malformed.** Raised by a
  `RegExp` **built at runtime** whose pattern does not compile
  (unbalanced parenthesis, over-nesting per the note below), whose flag
  string is unsupported, duplicated, or self-contradictory (`u` with
  `v`), and by `replaceAll` given a `RegExp` without `g`.

  **A literal never reaches it.** `/(/ ` and `/a/q` are rejected at
  check time (S100), which is invariant 6 — the same failure, moved to
  the earliest point that can see it. The trap exists for the dynamic
  constructor, where the pattern is not known until it runs.

  `replaceAll` without `g` is the exception worth naming: a *literal*
  argument is statically known to fail, so it belongs in the checker
  too rather than in this trap.
- **`regex-budget-exhausted` — matching ran too long.** §11.2's test
  decides it: this is *not*
  data — a config file's bad number is data, a pattern that blows its
  budget is the pattern author's error — and there is **no
  representable sentinel**. `test` returns `boolean`, where `false`
  collides with a real no-match (Q24's zeroed-`get` objection
  verbatim); `search` returns `i32`, where `-1` collides with a real
  no-match (Q20's Invalid-Date objection verbatim). The budget is a
  **Context field**, host-settable via `subscript_rt_ctx_set_regex_budget`,
  the same shape as `subscript_rt_ctx_seed_random` and `subscript_rt_ctx_set_now`
  and therefore part of the deterministic Context state (§0.3).
- **Pattern nesting: fixed upstream, no shim work needed.**
  *(Corrected 2026-07-27.)* This section first required the shim to
  pre-check nesting depth, because the feasibility investigation —
  measuring `regress` **0.10.4/0.10.5** — found `Regex::new` to be
  recursive-descent with no depth limit, where 8000 nested groups was
  an **unrecoverable process abort**.

  Upstream fixed it on 2026-07-07 (`MAX_NESTING_DEPTH = 256`), after
  the `v0.11.1` tag and before the commit this project vendors.
  Verified in the pinned tree: depth 200 is `Ok`, depth 300 and depth
  8000 both return `Err("Regular expression is too deeply nested")`.

  A clean `Err` is a path the shim must handle anyway — every malformed
  pattern takes it — so the hazard collapses into the existing
  compile-failure route with no separate rule.

### 15.5 Caching the compiled pattern is contract, not optimization

Measured on 1000 short subjects with `^enemy_(\d+)_hp(\d+)$`:

| | per frame | per call |
|---|---:|---:|
| compiled once | 374 µs | 374 ns |
| recompiled per call | 2682 µs | 2682 ns |

Recompiling is **7× worse** and costs 16% of a 16.7 ms frame for a
thousand matches. A compiled `RegExp` is cached in Context memory and a
literal is compiled once; this is required, not an optimization to
consider later.

**This table is a dated one-off and stays one, by decision** (owner,
2026-07-27, under §15.7's rule). The recompiling row describes a build
that does not cache, and **no shipped API reaches it** — compilation
always goes through the cache — so there is no behaviour a test could
observe. The row states why the cache is contract; it is not a
measurement anything can drift away from. Measured 2026-07-27 on the
vendored tree.

#### 15.5a Lifetime — the cache is bounded by patterns, the handle is not exempt from `Context.collect`

*(Added 2026-07-27 by the P23 Phase Review, which measured a Context
growing **1.8 MB → 40.4 MB** over ten frames that each called `Context.collect()`, of 2000
distinct dynamic patterns, and a regex literal evaluated inside a
200 000-iteration loop retaining **181 MB** that `Context.collect()` could not
reclaim — against 0 MB for the same literal hoisted to a constant.)*

A collection is the memory model for an object that nothing reaches
(`compiler.md` §342). Regex state is not outside it:

- **A `RegExp` handle is an ordinary Context allocation.** `Context.collect()`
  reclaims an unreachable one exactly as it reclaims any other object,
  and the handle's match state (`matchStart`/`matchEnd`) dies with it.
  The `delete` path does the same: `Context.free(re)` releases a value
  from `new RegExp(…)`, with its source and its flags, and releases
  nothing for a regex literal (`compiler.md` §423).
  A store entry that outlives its handle is a leak, and — because the
  entry keeps answering — also the mechanism by which a stale handle
  can be read after its block is reused.
- **The compiled-pattern cache is keyed by `(source, flags)` and is
  retained for the Context's lifetime.** Its size is bounded by the
  number of **distinct patterns the program compiles**, not by the
  number of evaluations. That is the bound §15.5 buys, and it is the
  right one: a program's literals are a finite set fixed at compile
  time.
- **A pattern built at runtime is therefore the one growth path**, and
  it is the host's to bound — a Context fed unbounded distinct patterns
  accumulates unbounded compiled patterns, by design, the same way it
  accumulates any other deliberately retained state. Stated so that a
  host reading §15.5 does not conclude the cache is self-limiting.
- **A literal is compiled and allocated once per module**, not once per
  evaluation. Lowering a literal to a per-evaluation constructor call
  makes the common spelling — a literal used inside a loop — allocate
  on every iteration, which is what the measurement above found.

### 15.6 The vendored fork, and its base

**A Cargo git dependency on the fork's `subscript-exec-budget` branch**,
based on the upstream default branch after `v0.11.1` — not on the tag.

```toml
regress = { git = "https://github.com/infosia/regress", branch = "subscript-exec-budget" }
```

*(Corrected 2026-07-27. This first specified a **git submodule**, from
reading CLAUDE.md's "pin external sources as git submodules or fetched
artifacts" as naming the permitted forms. It does not: the rule forbids
**filesystem paths** in committed files, and a git URL is not one. A
Cargo git dependency is a fetched artifact pinned by `Cargo.lock` to an
exact commit — the same reproducibility as a submodule, without
`.gitmodules`, without a `vendor/` tree, and without every clone having
to `submodule update`. The workspace already resolves git dependencies
this way for other crates.)*

The branch base is deliberate — not the tag. The commits between
`v0.11.1` and the pinned base include **`Harden regress against stack
overflow`**, which removes §15.4's second hazard outright. Branching
from the tag would have re-introduced a defect this contract had
written a workaround for.

Upstream publishes tags (`v0.7.0` … `v0.11.1`) but the fork carried
none; they are fetched from upstream by ref rather than assumed.

**The version this contract targets is `0.11.1`+, not the `0.10.4` the
feasibility investigation measured.** The design it produced ports —
`MatchAttempter`, `try_at_pos` and the `'nextinsn` loop are all still
there — but **its measurements did not**: the overhead ratios and the
blowup figure were taken on 0.10.4. They were re-measured on the
vendored tree; §15.1 carries the vendored-tree numbers and marks which
of the three measurement rounds each figure came from. No 0.10.4
figure is cited as evidence anywhere in this contract.

`regress` has no execution budget at any version, so the patch is ours.

**A first version was written against 0.10.4 and did not port
mechanically** — it failed to apply even to 0.10.5, where
`classicalbacktrack.rs` changed its SCM calls, its non-greedy
backtracking and its anchor instructions. Its design was reused and the
file itself is gone; the patch that shipped was written against the
vendored tree and measured there.

The API shape it settled is right and is contract:

```rust
Regex::find_budgeted(&self, text: &str, budget: u64)
    -> Result<Option<Match>, BudgetExhausted>
```

`Ok(Some)` is a match, `Ok(None)` is a completed search with no match,
`Err` is the trap. §15.4's requirement that exhaustion never look like
a miss is satisfied by the type, not by a convention.

#### 15.6a Repeated matching — a start offset, never a slice

`replace`, `replaceAll`, `split` and empty-match iteration all search
again from a position. The fork carries a second entry point for that,
and it is contract that they use it:

```rust
Regex::find_from_budgeted(&self, text: &str, start: usize, budget: u64)
    -> Result<Option<Match>, BudgetExhausted>
```

- **The engine receives the whole subject.** `start` is where matching
  begins; `start` and every returned range are **absolute UTF-8 byte
  offsets** into that subject, the same domain as Q5 and as
  `search`'s return.
- **A caller must not emulate this with `&text[start..]`.** Assertions
  are defined against the whole subject: `\b`, lookbehind, and `^`
  without `m` all inspect what precedes `start`. Slicing hides it and
  the engine cannot tell the difference — it reports a match that ECMA
  says does not exist.

  This is not hypothetical. The shim first sliced, and
  `"XXX".replaceAll(/(?<=X)X/g, "Z")` produced **`XZX`** where node
  gives **`XZZ`**: after the first replacement the lookbehind was
  looking at the start of a slice instead of at the preceding `X`. The
  entry point exists because of that divergence.
- **The distinction survives repetition.** `Err(BudgetExhausted)` stays
  distinct from `Ok(None)` on the *n*-th search, not only the first.
- **Late exhaustion traps the whole operation.** A `replaceAll` that
  exhausts on its fourth match returns no string at all — never a
  partially substituted one. §15.4's rule is about the operation, not
  about a search.
- **`split` ignores an empty separator at the terminal position** of a
  non-empty subject, matching ECMA: `"ab".split(/(?:)/)` is
  `["a","b"]`, not `["a","b",""]`.

**The fork is permanent, and that is the project's rule rather than a
judgement about this patch.** CLAUDE.md's non-goals forbid upstreaming
outright (owner, 2026-07-27): this project forks and pins, and does not
carry patches toward acceptance. The reasoning is visible here — a
patch shaped for upstream would have to be one fuel/cancellation API
across the iterator, ASCII, UTF-16 and PikeVM paths rather than a UTF-8
one-shot, plus a policy for the prefix search and backreferences, which
is a different and larger patch than the one this project needs.

*(This section previously said upstreaming "remains worth doing" and
did not gate P23. The first half is now retracted as policy; the second
was always true.)*

**Sequencing.** The patch is authored and reviewed here first; the fork
and its push are the owner's (network operations are, CLAUDE.md). P23
may be implemented against the unpatched crate while the branch is
being prepared, but it **cannot be COMPLETE** until `Cargo.lock` pins a
commit carrying the budget: §15.4 makes exhaustion a trap the contract
requires, and a build without it ships the 2.61-second hang §15.1
measured.

**Pinned 2026-07-27 at `1e1d0a90`**, which carries two commits — the
execution budget, and the start-position entry point §15.6a requires.

### 15.7 Corpus and gate (pre-registered)

Accept: a battery over `test`/`search`/`replace`/
`replaceAll`/`split`, captures via `matchStart`/`matchEnd`, **a
non-ASCII subject pinning that offsets are bytes**, empty-match
iteration, and every ECMA `$` form including `$1`–`$99` and `$<name>`.
Reject: `exec`, `match`, `matchAll`, `lastIndex`, `groups`, each S014
naming **the language gap that blocks it**, not the surface form.

**The `tsc` gate does not cover these, and cannot.** `corpus/reject` is
excluded from `tsconfig.json` deliberately: a reject entry is usually
*valid* TypeScript that this language narrows away (invariant 5), so
`tsc` accepting it is the expected result, not a failure to detect.
The prelude's omission of `match`/`exec` does mean an editor flags them
— which is the point of invariant 5 — but that is a property of the
prelude, checked by the S014 positions above, not by the `tsc` run.

Traps, tuple-identical across tiers, as `cemit` tests: **both kinds of
§15.4**. `regex-budget-exhausted` on a first search and on a **later**
search of a repeated operation, the latter asserting no partial result;
and `regex-error` on each of its reachable paths — an uncompilable
dynamic pattern, an unsupported flag, a duplicated flag, `u` with `v`,
and `replaceAll` without `g`. *(A nesting-depth trap was also listed
here; §15.4 records that upstream fixed the hazard, so an over-nested
pattern takes the ordinary compile-failure route.)*

The accepted flag set — `d g i m s u v` — is pinned by corpus entry,
and **sticky `y` is rejected**, naming `lastIndex` as the language gap
that blocks it (§15.3): `y` is meaningless without the mutable
`lastIndex` this contract omits. `d` is accepted and inert until an
`indices` surface exists.

Gate: the standing differential gate byte-exact on both tiers; `tsc`
zero errors with unchanged config; goldens from the dev tier; rejects
at pinned S014 positions; and
**a linked-binary size line**.

The size line is **a matched pair**: two programs differing only in
whether they call a regex, both reaching everything else the other
reaches. §15.1 got the number wrong twice, and the second time the
error was entirely methodological — the two programs compared did not
otherwise match, so a 4.25 MB table only one of them reached was
attributed to regex. A size measurement that does not name what both
sides link is not evidence.

**It must be committed as something that runs.** *(Added by the P23
Phase Review, which found this the one pre-registered gate item with no
test, no script and no `benchmarks/` entry — nothing in the repository
reproduced it and nothing failed if it drifted. It is also the number
the phase got wrong twice, so it is the last one that should have been
left unguarded.)* The same applies to §15.1's overhead table and
§15.5's caching table: a figure this contract cites as evidence is
either reproducible from the repository or marked as a one-off
measurement with the date it was taken. Both forms are acceptable; an
unreproducible figure presented as a standing fact is not.

## 16. Workers (Q35)

Owner decision 2026-08-02: Workers are standard library. The model,
runtime layer, and register entry: `compiler.md` §38–§40,
`collisions.md` Q35. This section is the script-facing surface; the
whole ambient was verified `tsc`-clean before contracting
(`specs/tracking/workers.md`, round-3 probes).

### 16.1 Surface

```ts
declare class Inbox<T extends object> {
  private constructor();
  wait(): T | null;   // blocks; null = closed and drained
  poll(): T | null;   // never blocks
}
declare class Outbox<T extends object> {
  private constructor();
  post(message: T): void;
}
declare class Worker<In extends object, Out extends object> {
  private constructor();
  static spawn<In extends object, Out extends object>(
    entry: (inbox: Inbox<In>, outbox: Outbox<Out>) => void,
  ): Worker<In, Out>;
  post(message: In): void;
  poll(): Out | null;  // never blocks; null = nothing available
  receive(): Promise<Out | null>;  // null = the worker ended and the outbox is empty
  close(): void;       // worker-side wait() then observes end-of-input
  join(): void;        // traps (kind 22) if the worker Context trapped
}
```

`Worker.spawn` runs `entry` on a runtime-owned thread with a fresh
Context of the same program image (§38 isolation). The spawning
side never blocks: `post` enqueues, `poll` returns `null` when
nothing is available, and the blocking receive (`Inbox.wait`)
exists only on the worker side, on the worker's own thread. `close`
then `join` is the orderly shutdown; releasing a Context closes,
joins, and frees its live workers. A Worker cannot spawn a Worker:
`Worker.spawn` in a Worker Context traps `worker-spawn-in-worker`
(compiler.md §275).

*(Revised 2026-11-22, `compiler.md` §349.)* `receive()` returns a
handle that completes with the next message, or with `null` after the
Worker ended and its outbox is empty. A message that is in the outbox
at the call completes the handle at the call. A receive that waits
completes at a scheduler step of the Context, and receives that wait
get the messages in call sequence. While a receive waits, `poll()`
returns `null`. If the Worker Context trapped and its outbox is empty,
the receive traps the Context as `join()` does (kind 22, at the trap
site of the Worker). The spawning side still does not block in a
call: only a driver that owns its loop and has no pending task waits
for a Worker (§349 rule 11; `subscript_rt_ctx_async_wait`,
`ReloadSession::async_wait`). A host that owns its loop steps while
the pending count is not zero.

### 16.2 Messages

A message type is a plain reference class whose fields are all
**transferable**: sized numerics, `boolean`, enums, string-literal
union aliases, value classes, `string`, and `FixedArray` of
transferable element types. No reference, growable-array, function,
or nullable fields. Delivery copies the payload bytes (invariant 1
makes the copy tier-portable) and, for each `string` slot, the
string's bytes; the receiving side materializes a fresh
Context-owned instance and one fresh Context-owned string per slot.
The sender's object and its strings are unaffected, and mutations
after `post` are not visible to the receiver. *(Revised 2026-09-03,
`compiler.md` §84: `string` joined the transferable set; v1 excluded
it. Accept adds `a182`; reject adds `r182`, `r183`; retired:r108.)*

### 16.3 Entry and affinity rules

The `spawn` argument is a directly named module-level function of
the exact entry shape — synchronous, non-capturing, `void` return.
`Worker`, `Inbox`, and `Outbox` values are Context-affine: legal as
locals and call arguments, never as module globals, class fields,
array elements, or lambda captures. `new` on any of the three is
rejected (the ambient's private constructors already make it
`tsc`-illegal; the checker rejects independently). Corpus pins and
diagnostics: `compiler.md` §40.

## 17. R28 — binary32 bit access: `Math.f32ToBits`, `Math.f32FromBits`

Origin: downstream request R28, 2026-08-15, at pin `2029350`. The
downstream generates encoders for GPU records that interleave `u32`
and `f32` members at fixed offsets. A script encodes each integer
width with shifts and masks. No script operation reads or writes the
bits of a float. An IEEE-754 encoder in script arithmetic needs
branches for subnormals, infinities, NaN, and round-to-nearest-even.
The downstream refuses that encoder because no script can check it
against a reference. The request is binary32 only; WGSL has no f64.

### 17.1 Rule

Two new `Math` members:

    Math.f32ToBits(value: f64): u32
    Math.f32FromBits(bits: u32): f64

`f32ToBits(value)` narrows `value` to binary32 with the `fround`
rule, then returns the bit pattern as `u32`. If the narrowed value
is NaN, the result is `0x7FC00000`. Hardware and Rust casts give a
NaN result an unspecified payload; the canonical pattern makes the
result one value on every tier and platform.

`f32FromBits(bits)` returns the binary32 value of `bits`, widened
to `f64`. The widening is exact: every binary32 value is a binary64
value. For a NaN pattern, the payload of the returned `f64` is not
observable in script; the next `f32ToBits` canonicalizes it.

Laws, for every `x: f64` and every `b: u32`:

- `Math.f32ToBits(x) === Math.f32ToBits(Math.fround(x))`.
- If `x` is not NaN,
  `Math.f32FromBits(Math.f32ToBits(x)) === Math.fround(x)`.
- If `b` is not a NaN pattern,
  `Math.f32ToBits(Math.f32FromBits(b)) === b`.
  A NaN pattern gives `0x7FC00000`.
- `Math.fround(Math.f32FromBits(b)) === Math.f32FromBits(b)`.

Neither member traps. Arity errors keep the S014 path; an argument
of the wrong numeric type keeps the S007 path.

JS has no such members: JS reaches the bits through `Float32Array`
or `DataView`, and the language has neither. The two names collide
with no lib member, so `collisions.md` is unchanged. A program that
calls them does not run under `node`; corpus semantics come from
IEEE-754, not from a `node` run.

### 17.2 Changes by site

- `prelude/lang.d.ts`: merge the two members into the lib `Math`
  interface (§0.1 mechanism).
- `compiler/src/hir.rs`: `MathFn` gains `F32ToBits` and
  `F32FromBits`, appended last so `ALL` order and `f as usize`
  indexing stand (35 → 37). `MathFn` gains `symbol()` on the
  `NumFn` pattern. The 35 existing symbols do not change. The new
  symbols are `subscript_rt_math_f32_to_bits` and
  `subscript_rt_math_f32_from_bits`. The `name()` doc no longer
  claims the member name is the symbol suffix.
- `compiler/src/check/expr.rs` (`check_math_call`): `F32ToBits`
  takes `f64` and returns `u32`; `F32FromBits` takes `u32` and
  returns `f64`.
- `codegen/src/lower/mod.rs`: import signatures `(ctx, F64) -> I32`
  and `(ctx, I32) -> F64`; the declare loop uses `symbol()`.
- `codegen/src/cemit.rs`: the `Callee::Math` call uses `symbol()`;
  the extern table gains
  `extern uint32_t subscript_rt_math_f32_to_bits(void* ctx, double x);`
  and
  `extern double subscript_rt_math_f32_from_bits(void* ctx, uint32_t bits);`.
- `codegen/src/jit.rs`: register the two symbols.
- `runtime/src/math.rs`: `f32_to_bits(x: f64) -> u32` and
  `f32_from_bits(bits: u32) -> f64`, pure. `runtime/src/ffi.rs`:
  the two `extern "C"` wrappers over Context.
- Generated API reference: `MathFn::ALL` drives it; regenerate.

Both tiers call the same runtime symbol (§0.2), so the tiers agree
by construction.

### 17.3 Corpus and gate (pre-registered exit criteria)

Red first, at the contract pin: the checker rejects
`Math.f32ToBits` and `Math.f32FromBits` as unknown members. Record
the rejection for `a135` and `r127` before the implementation.

- `corpus/accept/a135-f32-bits.ts` + `.expected` (golden from the
  dev JIT). Pins, printed and byte-exact across both tiers:
  `f32ToBits(1)` is `1065353216`; `f32ToBits(1.1)` equals
  `f32ToBits(Math.fround(1.1))` and is `1066192077`;
  `f32ToBits(-0)` is `2147483648`;
  `f32ToBits(Number.POSITIVE_INFINITY)` is `2139095040`;
  `f32ToBits(1e300)` is `2139095040` (overflow saturates to
  infinity); `f32ToBits(Number.NaN)` is `2143289344`;
  `f32FromBits(1)` prints the subnormal `2^-149`;
  `f32ToBits(f32FromBits(1))` is `1` (round trip);
  `f32ToBits(f32FromBits(2139095041))` is `2143289344` (NaN
  pattern canonicalizes).
- `corpus/reject/r127-f32-frombits-f64-arg.ts`: an `f64` argument
  to `f32FromBits` fails with S007 at the call line.
- Unit tests in the same commit: runtime `math.rs` pins the
  canonical NaN, `-0`, the subnormal, the overflow, and the round
  trip; `ffi.rs` covers both wrappers; a checker test pins the
  S007; a cemit test asserts the two extern declarations and a
  `symbol()` call line.
- Counts: accept single files 133 → 134; accept source files
  135 → 136; rejects 122 → 123; goldens 134 → 135.
  `docs/generated/corpus-index.md` and the API reference
  regenerate byte-exact.
- Gates: `cargo test --offline --workspace` in both profiles;
  zero-warning `cargo build --offline --workspace --all-targets`;
  `cargo fmt --check`; `./node_modules/.bin/tsc -p tsconfig.json`;
  every pre-existing golden and `.expected` byte-identical.

## 18. R34 — the bytes of a value: `Context.bytesOf`, `bytesInto`, `fromBytes`

Origin: downstream request R34, 2026-08-22, at pin `ba6aa2e`. R33
(compiler.md §62) made the C layout of a schema class equal its WGSL
layout. The upload path takes `u8[]`. No construct yields the bytes
of a value class or of a `FixedArray`, so the downstream generates
one encoder per schema over `Math.f32ToBits`. This section adds the
bytes path that R33 exists to enable.

Measurements at the pin, on this host:

1. `Context` is an ambient namespace with `collect`, `free`, and
   `suspend` (`prelude/lang.d.ts`; `compiler/src/ambient.rs`
   `context_fn`; `hir::AmbientFn`). A member outside that set fails
   with S014 "`Context.<name>` is outside the accepted Context
   subset". `JSON.parse<T>` is the model for an explicit type
   argument on an ambient call (`compiler/src/check/json.rs`).
2. A dynamic array is a runtime object: `subscript_rt_array_new(ctx,
   elem_size, pos_id)`, `subscript_rt_array_len`,
   `subscript_rt_array_data` (`runtime/src/ffi.rs`). `u8[]` has
   element size 1.
3. Both tiers zero a fresh aggregate (`zero_bytes` in
   `codegen/src/lower/func.rs`; `memset(&_this, 0, sizeof _this)`
   in `codegen/src/cemit.rs`). C11 does not specify the padding
   bytes after a struct assignment or a by-value return *(docs)*;
   clang 21 at `-O2` preserved them in one probe. The rule below does
   not depend on that.
4. `codegen/src/layout.rs` holds every field offset, size, and
   `FixedArray` stride, so the compiler knows every padding byte of
   a type.

### 18.1 Rule

Three new `Context` members:

    Context.bytesOf<T>(value: T): u8[]
    Context.bytesInto<T>(value: T, target: u8[], offset: u32): void
    Context.fromBytes<T>(bytes: u8[], offset: u32): T

1. `T` is explicit, as every generic in subscript. A missing or
   extra type argument is S014.
2. `T` is a `@ValueType` value class, a `FixedArray<E, N>`, a sized
   numeric, a `boolean`, or an enum (compiler.md §360). Every
   byte of `T`'s storage, transitively through value-class fields
   and `FixedArray` elements, is a sized numeric, a `boolean`, an
   enum, or padding. Any other `T` — a reference
   class, a `string`, a handle, a nullable, a function, a
   string-literal alias, a boundary struct or a `FixedArray` with
   any of those in its storage — is an S100 that names `T` and, for
   a field, the field.
3. The argument `value` has type `T` (nominal equality); the arrays
   are `u8[]`; `offset` is `u32`.
4. `bytesOf` returns a new `u8[]` of length `sizeof(T)` (the layout
   size, compiler.md §62 rule 1 included). Field bytes are the
   storage bytes in memory order (little-endian on every dev
   target). **Every padding byte is zero.** `bytesInto` writes the
   same `sizeof(T)` bytes into `target` at `offset`.
5. `fromBytes` returns a `T` whose storage is the `sizeof(T)` bytes
   at `offset`, padding included. No constructor and no field
   initializer (compiler.md §57) runs.
6. `bytesInto` and `fromBytes` trap (kind 1, `IndexOutOfBounds`)
   when `offset + sizeof(T)` exceeds the array length. The message
   names the offset, `sizeof(T)`, and the length. The comparison
   is exact; it does not overflow.
7. Both tiers produce the same bytes. The dev tier copies from the
   aggregate storage (`Repr::Agg { size }`), or stores and loads a
   scalar through its representation; the ship tier copies
   with `memcpy` and `sizeof`. Both then zero the padding ranges
   that the compiler computes from the layout, so the output does
   not depend on what a C copy did with padding.
8. Nothing else changes: copy-on-assign, Worker messaging, the
   value-class whitelist, and the host ABI. No overridden class
   crosses the host ABI by value; the bytes path is the channel.

### 18.2 Changes by site

- `prelude/lang.d.ts` `namespace Context`: the three declarations.
- `compiler/src/ambient.rs`, `compiler/src/hir.rs`: the three
  members as typed intrinsics (an `ExprKind` or an `AmbientFn`
  extension with a type payload — the coding agent's call); the
  layout-element check for rule 2.
- `compiler/src/check/expr.rs`: the call forms with explicit type
  arguments; the rejections of rules 1–3.
- `codegen/src/layout.rs`: a public padding-range computation for
  a type (the ranges of bytes that are not a scalar), shared by
  both tiers.
- `codegen/src/lower/func.rs`, `codegen/src/cemit.rs`: the copies,
  the padding zeroing, the range trap at the call's trap site.
- `runtime/src/ffi.rs`: only if a new entry point is needed (an
  array construction from a byte span); the existing
  `array_new`/`array_push`/`array_data` may suffice.

### 18.3 Corpus and gate (pre-registered exit criteria)

Red first, at the contract pin: `Context.bytesOf` fails with the
S014 in item 1 (this host).

1. `corpus/accept/a142-bytes-of.ts` + `.expected`: `Vec3f` with
   `align: 16`; a `FixedArray<Vec3f, 2>`; prints
   `bytesOf(array).length` (32); prints all 16 bytes of one element
   (`1.0, 2.0, 3.0` → `0,0,128,63,0,0,0,64,0,0,64,64,0,0,0,0`);
   `bytesInto` at an offset into a longer `u8[]` and a byte read at
   that offset; `fromBytes` round-trip printed through field reads.
   Golden from the dev JIT; ship byte-identical.
2. `corpus/reject/r138-bytes-of-reference-class.ts`: `bytesOf<Node>`
   on a plain class; S100 names `Node`.
3. `corpus/reject/r139-bytes-of-string-element.ts`:
   `bytesOf<FixedArray<string, 2>>`; S100.
4. `corpus/trap/t51-bytes-into-range.ts` + `.expected`: `bytesInto`
   with `offset + sizeof(T)` past the end; kind 1 on both tiers.
5. Unit tests in the same commit: a boundary struct with a `string`
   field (an inline ambient mirror) is S100 with the field name; a
   missing type argument is S014; `bytesOf` of a `Mixed { a: f32;
   p: Vec3f }` value is 32 bytes with zero at 4..16 and 28..32 on
   both tiers (a `fromBytes` from a non-zero-padding source, then
   `bytesOf`, shows zero padding); the padding-range computation
   for `Vec3f`, `Mixed`, and `FixedArray<Vec3f, 2>`.
6. Counts: accept `.ts` 140 → 141; `.expected` 141 → 142; rejects
   133 → 135; trap corpus 50 → 51. The generated docs regenerate.
7. Gates: `cargo test --offline --workspace` in both profiles;
   zero-warning build; `cargo fmt --check`; the `tsc` gate; every
   pre-existing golden and `.expected` byte-identical.

## 19. Error classes, `Error.prototype.toString`, and the URI functions (2026-09-27)

Origin: the ES2022 gap inventory, batch 4. The owner decided on
2026-09-27 that a new Error class does not turn an existing trap into
an exception: a runtime fault stays a trap (`compiler.md` §115). Each
form below is `tsc`-clean at the ES2022 lib (`tsc` 5.9.2).

### 19.1 Four more Error classes

`RangeError`, `ReferenceError`, `EvalError`, and `URIError` join
`Error`, `SyntaxError`, and `TypeError` under `compiler.md` §115.1: the
same layout, a kind tag per class, `instanceof` by the tag, `name` set
by the constructor, and one static type for the seven names. No
existing trap changes: `repeat(-1)`, a radix or digit count out of
range, and every other runtime fault stay traps. Measured on `node`
v24.18.0: `new RangeError("m")` has `name` `RangeError`, `message` `m`,
and `instanceof Error` true, and the same holds for the other three.

### 19.2 `Error.prototype.toString()`

`toString(): string` on any of the seven classes returns the ECMA form
that `compiler.md` §115 already uses for an uncaught report: the `name`
alone when the `message` is empty, the `message` alone when the `name`
is empty, and `name + ": " + message` otherwise. Measured: `RangeError:
m`; with `name` `""` and `message` `x`, `x`; with `name` `N` and
`message` `""`, `N`.

### 19.3 `encodeURIComponent`, `encodeURI`

`encodeURIComponent(s: string): string` and `encodeURI(s: string):
string` percent-encode the UTF-8 bytes of `s` with upper-case hex.
`encodeURIComponent` keeps `A–Z a–z 0–9 - _ . ! ~ * ' ( )`;
`encodeURI` also keeps `; , / ? : @ & = + $ #`. Both are total: the
only JavaScript failure is a lone surrogate, which a UTF-8 string
cannot hold (Q5). The argument is a `string`; the lib's
`number | boolean` forms are coercions and stay rejected (Q25).
Measured: `"a b"` → `a%20b`; `"héllo"` → `h%C3%A9llo`; `"😀"` →
`%F0%9F%98%80`; `"a&b=c/d?e#f"` → `a%26b%3Dc%2Fd%3Fe%23f` and
`a&b=c/d?e#f`; `";,/?:@&=+$#"` → all escaped and unchanged; `"%"` →
`%25`; U+2028 → `%E2%80%A8`.

### 19.4 `decodeURIComponent`, `decodeURI`

`decodeURIComponent(s: string): string` and `decodeURI(s: string):
string` decode each `%XX` escape to its byte and read the result as
UTF-8. `decodeURI` leaves an escape of `; / ? : @ & = + $ , #` as it is.
Malformed input raises `URIError` (§19.1), because a malformed string
is data, as in `JSON.parse` (`compiler.md` §115.7): a `%` without two
hex digits, a byte sequence that is not UTF-8, an overlong form, and
an encoded surrogate. The message is this project's
(`decodeURI: malformed escape at byte <N>`, with the UTF-8 byte offset
of the `%`), not `node`'s `URI malformed`, so an entry that prints it
is not `js-comparable` (C6). Measured: `a%20b` → `a b`; `%E2%82%AC` →
`€`; `%F0%9F%98%80` → `😀`; `%3B%2F%3F` → `;/?` and `%3B%2F%3F`; `%`,
`%zz`, `%C3`, `%ED%A0%80`, `%C0%80`, `%FF` → `URIError`.

### 19.5 Corpus

`a267-error-classes-and-uri`: the four classes, `instanceof`, `toString`
in each of the three name/message cases, every §19.3 row, and every
§19.4 success row, with each failure row caught and printing only
`e instanceof URIError` and `e.name` (`js-comparable` against `node`).

### 19.5 `stack` and `cause` stay rejected (2026-10-07)

`Error.stack` and `Error.cause` are rejected at the
`ErrorMemberOutsideSurface` site (`compiler.md` §173 rule 1); `tsc`
5.9.2 accepts both. `stack`: the three execution tiers have no
call-stack representation with frames and source positions (node prints
the frames of the run). `cause`: it needs an arbitrary payload and an
absent-value model, and C7 provides no `undefined`. Reject entry
`r389`.

## 20. Modules that reach the outside world: the provisional default (2026-10-09)

**Status: provisional.** This section is a starting default for the
first outside-world modules. It is not a constraint on a later API.
When a later API has a better form for its problem, that form
replaces this default for that API, and the reason goes into the
section that decides it (`CLAUDE.md` core principle 14 applies: this
record is not a reason to refuse a better form).

Default: an outside-world API takes the shape of the Node.js API that
returns a `Promise`, with the same module specifier and function
names, so a program runs under `node` too and `node` serves as the
divergence detector. A form that needs an event loop, a callback, a
synchronous host call, a stream, or an `EventEmitter` is not taken.
Types narrow to this language's types (`Buffer` becomes `u8[]`), and
each narrowing is a collision row.

The host enables each such module, and the host does the I/O through
the §178/§184 completion functions (`compiler.md` §185).

Why: subscript runs inside applications, which address files by path;
the browser file APIs assume an origin-private store with handles. The
measurement of the alternatives is
`specs/tracking/s185-file-module-measurement.md`; the comparison of
the Node, File System Access, and File/Blob shapes is in `compiler.md`
§185.
