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
