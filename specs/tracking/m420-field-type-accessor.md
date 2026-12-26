# M420: the accessor of a field type decides the field

Measurement round of 2026-12-26 at `cdbf08f1` (arm64 macOS,
release CLI). The prototype is reverted. Origin: §418.5 item 1.

The rule that the prototype contradicts: a walk that reads field
types as data keeps `&self` and reads through `decided_field_type`
after a demand of its own (§418 rule 4, as implemented).

## Prototype

One accessor with `&mut self` gives the type of field `name` of
class `id`. It decides an undecided field, reports the diagnostic
of §419 for a field in progress, and returns the type. Each walk
takes `&mut self` and reads through it.

## A. Conversion

| Group | Result | Lines + / − | `&self` to `&mut self` | Copies added |
|---|---|---:|---:|---|
| `Context.bytesOf`, Worker message | converted | 24 / 28 | 2 functions | 2 |
| descriptor, class body, leaf handle, store path, header, completion | converted | 109 / 143 | 5 functions | 13 |
| boundary reader (`check/foreign_read.rs`) | not converted | — | — | — |
| `validate_layouts` | converted | 19 / 26 | the validator holds a mutable checker | 8 |
| JSON walks and generators, exception walk | converted | 94 / 85 | 14 functions | 12 |
| accessor and demands | | 13 / 67 | | |

Total: 12 files, 259 lines added, 349 removed. A copy is a clone
of a field list, a class record, or a type that removes a borrow
across the accessor. No index loop was necessary.

The boundary reader goes through a trait with `&self`
(`BoundaryClasses::class`, and the views of the scan). A mutable
checker there needs a change of that trait.

## B. What goes out

`demand_member_types`, `demand_value_fields`,
`demand_completion_fields`, and `demand_data_fields` (60 lines of
bodies), 11 calls from readers, and the demands of the leaf handle
and the store path. `demand_class_fields`, `decided_field_type`,
and the site `FieldTypeNotDecided` stay for the boundary reader.

## C. Behaviour against HEAD

| Check | Result |
|---|---|
| `subscript-compiler` tests | 2,147 passed, 2 failed, 1 ignored |
| `top_level_flow_before_bodies.rs`, `field_read_in_progress.rs` | pass |
| `check` of the 1,400 files of `corpus/` and `examples/` | no exit status and no text differs |
| Two JSON calls and one field with a type error | one diagnostic, the same position |

The two failures:

- `path_store_checks_are_linear_in_members_and_bindings`: 598 path
  checks for 50 members and 50 bindings; the limit is 400. The
  prototype scans the dependent members again.
- `every_value_shape_test_uses_the_apparent_type`: the recorded
  fingerprint of one changed function.

## D. Check time (user seconds, three runs)

Classes linked by a nullable field; each call is
`JSON.stringify` of the first class.

| Program | HEAD | Prototype |
|---|---|---|
| 30 classes, 30 calls | 0.090 / 0.083 / 0.081 | 0.085 / 0.085 / 0.085 |
| 60 classes, 60 calls | 0.706 / 0.699 / 0.703 | 0.710 / 0.710 / 0.726 |
| 120 classes, 60 calls | 2.191 / 2.209 / 2.205 | 2.253 / 2.243 / 2.243 |

The prototype is 0.9% to 2.6% slower at the median.

## E. A cost that is older than the prototype

At HEAD the JSON check grows faster than the product of classes
and calls: 30 by 30 takes 0.08 s, 60 by 60 takes 0.70 s (8.4 times
for 4 times the product), and 120 by 60 takes 2.2 s. 300 classes
and 200 calls do not end in 59 s. The checker of `a1c1d416` has
the same time for 120 by 120 (11.3 s). A chain of 60 distinct
classes in one JSON value is a contrived size.

## Result

The accessor form converts each reader except the boundary reader,
removes more lines than it adds, and changes no result of the
corpus. Its cost is the copies of part A and about 2% of check
time on a JSON-heavy program. Section §420 takes it.

## The landed form (§420)

Measured on the tree that §420 lands, against the checker of
`cdbf08f1` (user seconds, three runs for the first two tables, two
runs for the third).

Classes linked by a nullable field, `JSON.stringify` of the first
class:

| Program | `cdbf08f1` | §420 |
|---|---|---|
| 30 classes, 30 calls | 0.105 / 0.105 / 0.105 | 0.106 / 0.105 / 0.105 |
| 60 classes, 60 calls | 0.901 / 0.904 / 0.912 | 0.903 / 0.907 / 0.905 |
| 120 classes, 60 calls | 2.904 / 2.915 / 2.905 | 2.950 / 2.950 / 2.933 |

One class with 20 annotated `i32` fields and N methods of 10
statements that read and write fields:

| Methods | `cdbf08f1` | §420 |
|---|---|---|
| 30 | 0.0081 / 0.0079 / 0.0080 | 0.0078 / 0.0077 / 0.0079 |
| 100 | 0.0211 / 0.0210 / 0.0210 | 0.0207 / 0.0204 / 0.0203 |
| 400 | 0.0771 / 0.0769 / 0.0768 | 0.0735 / 0.0734 / 0.0733 |

The first implementation round copied the class record for each
field expression: 0.23 s, 2.51 s, and 45.6 s for those three
programs. The Phase Review found it. The JSON programs above did
not show it.

More shapes, measured by the reviewer:

| Program | `cdbf08f1` | §420 |
|---|---|---|
| 200 linked classes, methods read a field of the next class | 0.11 / 0.11 | 0.10 / 0.11 |
| 100 `@ValueType` classes | 0.01 / 0.01 | 0.01 / 0.01 |
| 50 classes, 20 JSON calls each | 0.32 / 0.46 | 0.32 / 0.32 |
| One class with 300 fields | 0.01 / 0.01 | 0.01 / 0.01 |
| 300 methods, 5 calls each | 0.01 / 0.01 | 0.01 / 0.01 |
| 400 methods, with a mirror of 60 classes | 0.55 / 0.53 | 0.12 / 0.09 |

The last row is faster because the embedded header check does not
copy the set of mirror classes for each expression.

A copy that a reader makes holds a field name, a type, a position,
and flags. It holds no initializer and no body.

