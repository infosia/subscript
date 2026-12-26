<!-- §422 of the compiler contract. The index is `specs/blocks/compiler.md` §0. -->

## 422. The ship tier keeps a question mark in string data

*(Added 2026-12-26.)* Origin: backlog item 74, a finding of the
Phase Review of §421.

Problem, measured at `f6d1bd37`:

1. **The ship tier prints other bytes for a string with a C
   trigraph.** `print("What??!")` prints `What??!` in the
   development tier and under `node`. The ship tier prints
   `What|`, a zero byte, and the first byte of the next literal.
   `"(??) ok ??= ??/ ??' ??< ??> ??- end"` prints
   `(] ok # \ ^ { } ~ end` and bytes past the literal.
2. **Cause.** `c_string_literal` writes the byte `?` as it is. The
   C compiles with `-std=c11`, which translates the nine trigraphs
   of C. The length that the emitted code passes is the length of
   the source string, so the runtime reads past the shorter
   literal.
3. **No gate reports it.** No corpus entry has two question marks
   before one of ``= / ' ( ) ! < > -``.

### 422.1 Rules

1. **Each C string literal that the emitter writes has the bytes
   of its source.** The emitter writes the byte `?` as the escape
   `\?`. This covers each place that writes bytes of the program
   into a C literal: a string literal, the text of a template, a
   member of a string alias, a regex source and flags, a trap
   message or a position file name, a name in a descriptor or a
   metadata table, and the byte-array form of a long literal if it
   has a text form.
2. **One function writes the literal.** A place that builds a C
   string literal with its own escape rule calls that function, or
   states in a comment why its bytes cannot hold `?`, `"`, `\`, or
   a byte outside printable ASCII.
3. **The three tiers agree** on the bytes of each string.

### 422.2 Acceptance

1. **Red first.** An accept entry prints a string literal, a
   template text, a string alias member, and a regex source that
   hold each of the nine trigraphs, `??` at the end of a literal,
   and `???=`. It reads the length of each. At the pin the ship
   tier fails the differential gate on it. Its header has
   `js-comparable` if `node` gives the same output: measured.
2. A unit test of the function of rule 2: no output holds two
   adjacent `?` bytes, for an input with `??` at a split boundary
   of a long literal too.
3. A list in the Phase Review of each place of rule 1, with what
   it calls.
4. `tools/gate.sh full` passes. No golden of an existing entry
   moves.

### 422.3 Not in this section

- The C that a host writes. `codegen/src/host_source.rs` reads
  trigraphs in host headers already.

### 422.4 Open

1. The header name of a mirror goes into `#include "…"` with no
   escape (`codegen/src/cemit/emitter.rs`). A header file named
   `what??!.h` fails the ship build: `'what|.h' file not found`.
   A header name has no escape in C. No wrong value results.
   Contrived.
2. `cl` did not compile the escape `\?`. It is a simple escape of
   C *(docs)*.

### 422.5 Phase Review

Two rounds of the coding agent and one pass of a reviewer with no
context: CRITICAL 0, MAJOR 0, MINOR 2. Open item 1 is one of
them; the other was a comment whose claim was too wide, and round
2 corrected it.

The places that write bytes of the program into C (acceptance 3),
verified by the reviewer in `codegen/src`, `cli/src`,
`runtime/src`, and `bindgen/src`:

| Place | Bytes | Path |
|---|---|---|
| `cemit.rs`, class tables | runtime class names, class labels | `c_string_literal` |
| `cemit.rs`, position table | file names | `c_string_literal` |
| `cemit/emitter.rs`, data pool | string data | `c_string_literal` |
| `cemit/emitter.rs`, string aliases | alias members | `language_string_pointer` |
| `cemit/emitter.rs`, `cemit/access.rs` | host entry symbol, wire enum names | `c_string_literal` |
| `cemit/graph.rs` | string constants, regex data | `language_string_pointer` |
| `cemit/literal.rs` | the empty literal, template text | both |
| `cemit/receive.rs` | path labels, schemas | both |
| `cemit/watch.rs` | watch paths | `language_string_pointer` |
| `cemit/emitter.rs`, long literal | hexadecimal byte tokens | not a string literal |
| `cemit/emitter.rs`, view assert | a C identifier | cannot hold `?` |
| `cemit/emitter.rs`, `#include` | a header name | open item 1 |

`language_string_pointer` calls `c_string_literal`. No emitted
comment, `#line`, or character literal holds bytes of the
program.

Measured:

- Red: the ship output of `a563` from a binary of `b5b81783`
  differs from the golden at byte 0 (`#` for `?`). After the
  change its 189 bytes equal the golden. `node` gives the golden.
- The reviewer ran a probe with strings in fields, defaults, an
  alias, a `Map` key, a `switch`, JSON, a regex, `*/`, a final
  `??/`, a zero byte, and text outside ASCII: the two native
  tiers agree byte for byte, for literals of 3,999 to 70,000
  bytes too. A source file named `what??!.ts` and a directory
  named `a??` build and trap as other names do.
- `tools/gate.sh full` on the tree of round 1: `debug 4677/0/10
  release 4654/0/10 skips 2/0 clippy 5/10/12 goldens-moved 0 exit
  0`. Round 2 changed one comment, and the gate did not run
  again.
- `tools/hygiene.sh`: exit 0.

