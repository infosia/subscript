// corpus: reject/r651-nullable-alias-mirror-result
// purpose: compiler.md §407 rule 8: a foreign result of `A | null` does not cross the C boundary.
// corpus-ambient: yes
// exercises: mirror, wire-alias, nullable, foreign-result
// questions: compiler.md §407 rule 8
// tsc: accepts
// expected-error: S100 at line 11, the text names the foreign function

// @subscript-c-header include="host.h"
type Depth = CEnum<{ depth24plus: 0; depth32float: 1; }>;
declare function hostDepth(): Depth | null;
