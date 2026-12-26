<!-- §419 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 419. A reader that meets a field in progress names the annotation

*(Added 2026-12-26.)* Origin: §418.5 items 2 and 3.

Problem, measured at `171b8515`. A reader of a field type as data
(§418 rule 4) that meets a field whose type is in progress reports
the site `InitializerTypeCycle`:

```ts
class C { v = 3; s = JSON.stringify(new C()); }
```

```text
error[S100]: initializer type depends on its own undecided type
 --> 1:18
  = rule: Constructs outside the decided language surface are rejected.
```

| Program | Checker | `tsc` |
|---|---|---|
| `class C { v = 3; s = JSON.stringify(new C()); }` | S100, the text above | accepts |
| `class A { n = 1; s = JSON.stringify(g); }` and `const g = new A();` | the same | accepts |
| `class Editor { doc = new Doc(); snapshot = JSON.stringify(this.doc); }` with `Doc.owner: Editor \| null` | the same | accepts |
| `class C { v = 3; s: string = JSON.stringify(new C()); }` | accepts | accepts |

1. The site has the relation `TscRejects` (§309), so the
   diagnostic has no block. That relation holds for the other
   programs of the site (`const a = b + 1; const b = a + 1;` is
   TS7022). It does not hold for a reader: `tsc` accepts each row
   above, because the result type of the call does not depend on
   the field types.
2. The diagnostic names no form that the checker accepts. The form
   exists: an annotation on the field (row 4).
3. A program that S005 rejects gets this diagnostic as a second
   one, where `tsc` and the checker of `a1c1d416` report one
   (§418.5 item 3): `class Player { hp = 10; threat = weigh(new
   Enemy()) + 1; name = "p"; }` with `class Enemy { hp = 5; threat
   = 3; }` and `function weigh(p: Player): i32`. The structural
   comparison that states the relation to `tsc` decides a field
   that is in progress.

### 419.1 Rules

1. A reader of §418 rule 4 that meets a field whose type is in
   progress reports a site of its own, with the relation
   `Diverges` and the code S100. `InitializerTypeCycle` keeps each
   other program and its relation.
2. The message names the field and the form: the type of the field
   is read before its initializer has a type, and an annotation on
   the field gives the type. The position is the name of the field,
   as today. One diagnostic for one field.
3. The site has the blocks of §307 and §311: a program of the
   rejected form that `tsc` accepts, and the same program with the
   annotation, which the checker accepts. The witness of the site
   is that program (§154).
4. The structural comparison for the relation to `tsc`
   (`check/rejection_facts.rs`) does not decide a field that is in
   progress. A pair with such a field is not equal for the
   comparison. The program of problem 3 gets S005 only.
5. No program changes from accepted to rejected or back.

### 419.2 Acceptance

1. `corpus/reject/r662-…` is the first row of the table. Its header
   states that `tsc` accepts. Red at `171b8515`: the entry has the
   message of `InitializerTypeCycle` and no block, so the row of
   the reject table that names the new message fails.
2. A unit test: each of the three rejected rows gives one
   diagnostic of the new site, with the name of the field in the
   message; row 4 is accepted; `const a = b + 1; const b = a + 1;`
   keeps `InitializerTypeCycle`. Each `tsc` result is measured and
   stated in the test data.
3. A unit test for rule 4: the program of problem 3 gives exactly
   one diagnostic, S005. A control of the same shape where the
   compared field is decided keeps the note of the comparison.
4. The total checks of §154, §309, and §311 pass with the new
   site.
5. `check` of each file of `corpus/` and `examples/` against the
   checker of `171b8515`: no result differs, the new entry
   excepted.
6. `tools/gate.sh full` passes. No `.expected` golden moves.

### 419.3 Sections this one amends

- §418.5 items 2 and 3 are closed.
- §418.4, last item: the diagnostic is the one of this section.
