<!-- §420 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 420. The accessor of a field type decides the field

*(Added 2026-12-26.)* Origin: §418.5 item 1. Measured in
`specs/tracking/m420-field-type-accessor.md`.

Problem. A reader of a class field type as data has two pieces of
code: a demand that decides fields, and a walk that reads them
(§418 rule 4). No build check compares the two. The Phase Review
of §418 found each direction of a difference on programs that
`tsc` and the checker of `a1c1d416` accept:

- A walk that read more than its demand: `class Hud { w =
  layout.width; }` above `class Layout { margin = 4; width = 320;
  }` gave "internal error: class `Layout` field `margin` has no
  decided type".
- A demand that decided more than its walk: a descriptor literal
  in a field initializer, where the descriptor refers to the class
  of the field, gave a cycle diagnostic.

Each was fixed at its site. The form does not make the next one
unreachable.

### 420.1 Rules

1. One accessor gives the type of an instance field to a reader.
   It decides a field that is not decided. For a field whose type
   is in progress it reports the diagnostic of §419 one time and
   gives the error type. It is the only path from a reader to the
   type of an instance field.
2. A reader has no demand of its own. `demand_member_types`,
   `demand_value_fields`, `demand_completion_fields`, and their
   shared walk go out. So a reader decides exactly the fields that
   it reads.
3. The boundary reader (`check/foreign_read.rs`) reads classes of
   a mirror declaration only, and keeps its form. Each field of a
   mirror class has a declared type: the signature pass rejects a
   field of a mirror class that has no type annotation, with a
   diagnostic that names the field, and gives it the error type.
   So no field of a mirror class is undecided after that pass.
   Measured at `cdbf08f1`: a mirror file with `class C { v = 3; }`
   leaves `v` undecided, and the boundary reader then reports
   "initializer type depends on its own undecided type". `tsc`
   rejects that file (TS1046, TS1039). `declare class C { v: i32;
   w; }` has a diagnostic of its own today, and keeps it.
4. The sweep of §418 rule 4 stays, so a field that no reader
   reads has a type and its diagnostics.
5. No result changes: each program has the diagnostics of today,
   with the same count, text, and position.
6. The cost tests of the checker pass with no change of a limit.
   A copy of a field list that the accessor needs is a cost that
   the tracking note states.

### 420.2 Acceptance

1. `rg` finds no read of the type of an instance field in
   `compiler/src/check/` that does not go through the accessor,
   the boundary reader and the signature pass excepted. The round
   report lists each excepted site with its reason.
2. A unit test builds the violating form of each direction and
   proves that the form closes it: the two programs of the problem
   statement are accepted; `class C { v = 3; s =
   JSON.stringify(new C()); }` gives the diagnostic of §419 one
   time.
2a. A unit test for rule 3: a mirror file with `class C { v = 3;
   }` gives one diagnostic, at the field, with the text of rule 3;
   a mirror with `declare class C { v: i32; }` is accepted.
3. `subscript-compiler` tests pass. The only test data that
   changes is the fingerprint of a changed function in
   `apparent_type_shapes.rs`.
4. `check` of each file of `corpus/` and `examples/` against the
   checker of the pin: no exit status and no text differs.
5. The accepted corpus entries with each top-level class moved to
   the end of the file (the stress of §418.6): no result differs
   from the checker of the pin.
6. The tracking note has the check time of the three programs of
   its part D for the landed form.
7. `tools/gate.sh full` passes. No golden moves.

### 420.3 Sections this one amends

- §418 rule 4: a reader decides a field at the read. The sentence
  about the demand of a reader goes out.
- §418.5 item 1 is closed, the boundary reader excepted (rule 3).

### 420.4 Open

1. A mirror class with `readonly r = 3` is rejected with the
   diagnostic of rule 3, and `tsc` accepts it: a `readonly` field
   with a literal initializer is valid in an ambient class. The
   site has the relation `TscRejects`, so the diagnostic has no
   block. Before this section the same file had the cycle
   diagnostic. Contrived: a generated mirror declares each type.
2. The cost test of this section guards the class lookup of
   `embedded_header_projection` only. A copy of a class record in
   another reader has no test. A general guard needs a count in
   the copy operation.
3. The embedded header check reads mirror fields through the
   accessor of the boundary reader. Acceptance 1 lists it with the
   boundary reader.

### 420.5 Phase Review

Three rounds of the coding agent after the measurement round, and
two passes of a reviewer with no context.

| Pass | Finding | Fix |
|---|---|---|
| 1 (45 probes) | MAJOR 1: `embedded_header_projection` copied the class record, with its checked bodies, for each field expression: 0.16 s became 45.6 s for a class with 400 methods. MINOR 5: a JSON reader added a diagnostic after a field decision reported an error (rule 5); the `readonly` mirror form; a stale reason text; leftovers; the times of the note. | Round 2: a copy holds field facts only, and no copy runs before the test of the class kind; a cost test; the JSON check reports its own finding only if no field decision reported. |
| 2 (30 probes, round 2 only) | MINOR 2: the reason text of `FieldTypeNotDecided`; the range of the cost test. | Round 3: both texts. |

No CRITICAL or MAJOR is open. Pass 2 found no probe whose output
differs from the checker of `cdbf08f1`, and no added copy that
holds a body. The first implementation round stopped with no
change: a field of a mirror class can have no declared type, so
rule 3 got the rejection in the signature pass.

Measured:

- `tools/gate.sh full` on the tree of round 2: `debug 4666/0/10
  release 4643/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit
  0`. Round 3 changed two texts; after it `subscript-compiler` has
  2,152 passed and 1 ignored, and the gate did not run again.
- `check` of the 1,400 files of `corpus/` and `examples/` against
  the checker of `cdbf08f1`: no exit status and no text differs.
- 272 accepted corpus entries with each top-level class moved to
  the end of the file: no result differs, and no internal error.
- The check times are in the tracking note.
- `tools/hygiene.sh`: exit 0.

