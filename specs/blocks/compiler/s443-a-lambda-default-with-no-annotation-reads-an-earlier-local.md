<!-- §443 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 443. A lambda default with no annotation reads an earlier local

*(Added 2026-12-30.)* Origin: backlog item 95; §440.5 item 2.

Problem, measured at `f7041a2a`. Each program is the body of a
function. `tsc` accepts each row, and `node` runs it.

| Program | Here |
|---|---|
| `const M = (x: string): string => x;` `const L = (a: string, b = M(a)): string => a + b;` | S100 "`M` is read before its declaration in this block" |
| the same with `b: string = M(a)` | runs |
| the same with `M` a function, a `let`, or a method | runs |
| `const k = "q";` `const f = (): string => { const L = (a: string, b = k): string => a + b; return L("p"); };` | the build stops: `unknown local k` |
| the same with `b: string = k` | runs |
| `const M = …;` `const f = (): string => { const L = (a: string, b = M(a)): string => a + b; return L("p"); };` | the build stops: `unknown local M` |

`M` is declared before `L` in each row, so the S100 text is
false. The second group is a stop of the build for a default
that reads one outer `const`.

### 443.1 Rules

1. **An annotation of a parameter does not change what its
   default can read.** A default with no annotation checks in
   the scope and at the point where the same default with an
   annotation checks. The parameter has the type of the
   default, as it has now.
2. **A default with no annotation that calls a lambda declared
   before its own lambda is accepted** where the form with
   the annotation is accepted, and gives the same value.
3. **A default with no annotation, in a lambda inside another
   lambda, that reads a local of an outer function is
   accepted** where the form with the annotation is accepted.
   The build does not stop.
4. **Each present rejection of the annotated form stays for
   the form with no annotation**: a default that reads a
   lambda declared after its own lambda is S100 in both forms
   (`tsc` accepts; backlog), and a member of a group that
   needs a result type (§293) keeps its diagnostic.
5. **No other program changes.**

### 443.2 Acceptance

- Accept entries, Red at the pin: one with the forms of
  rule 2 (S100 at the pin), one with the forms of rule 3 (the
  build stops at the pin). Three tiers give the golden;
  `node` agrees.
- A test compares two verdicts that are derived separately:
  for each default expression of a list and each position of
  the lambda (a function body, a method, a lambda in a
  lambda, a lambda in a lambda in a method, the module top
  level, a block in a loop), the program with
  `b: T = e` and the program with `b = e` have the same
  verdict and, where they run, the same output. The list
  holds a call of an earlier `const` lambda (with and with no
  result annotation), an outer `const`, an outer `let`, an
  outer parameter, a call of a function, a method call on an
  outer local, a member of the same group, a later lambda,
  and the lambda itself where the checker ends (§440.5
  item 3 is not in this section; leave that form out and say
  so). The test states its cost.
- `check` of `corpus/` and `examples/` and `run` of the accept
  and trap entries: no difference from the pin apart from the
  new entries.

### 443.3 Not in this section

- A default that reads a lambda declared after its own lambda.
- A lambda whose default calls the lambda itself (backlog
  item 96), and a group of local lambdas where a default
  calls a member of the group (item 97). If the cause of this
  section closes one of them, the report states it.
