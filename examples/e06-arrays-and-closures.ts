// example: e06-arrays-and-closures
// teaches: Contrast fixed and growable arrays, use checked indexing, and transform values with map, filter, and reduce.
// differs-from-typescript: C5 permits const capture only while the callback remains non-escaping.
// see: corpus/accept/a06-fixed-array.ts, corpus/accept/a07-slice-pair.ts, corpus/accept/a13-closures-noncapture.ts, corpus/accept/a14-closures-capture.ts, corpus/accept/a44-array.ts, corpus/accept/a45-array-fn.ts, corpus/trap/t02-statements-after-fault.ts, corpus/reject/r10-escaping-capture.ts, collisions.md C5, collisions.md Q3-Q4, compiler.md §7

// Two array kinds and three transforms. The lesson is where the length lives,
// and what a callback is allowed to capture.
// Q12: this zero-argument void export is a host-callable script entry.
export function main(): void {
  // Q3: FixedArray stores exactly four i32 elements in place.
  const fixed: FixedArray<i32, 4> = [2, 4, 6, 8];
  // Q4: T[] owns Context-allocated growable storage.
  const growable: i32[] = [1, 2, 3, 4];
  growable.push(5);

  // Q3/Q4 and compiler.md §7: indexing either array is bounds checked.
  // An out-of-range access traps with index-out-of-bounds and stops the
  // Context; corpus/trap/t02-statements-after-fault.ts pins that rule.
  // arrays=4,6,5,5 reads the fixed length, one element, the grown length, and
  // the pushed element.
  print(`arrays=${fixed.length},${fixed[2]},${growable.length},${growable[4]}`);

  // Two const locals for the callbacks below to capture. Capture is the rule
  // this section shows.
  const scale: i32 = 3;
  const minimum: i32 = 8;
  // C5: map and filter finish before returning, so their callbacks may
  // capture these const values by value.
  const mapped: i32[] =
    growable.map((value: i32): i32 => value * scale);
  const filtered: i32[] =
    mapped.filter((value: i32): boolean => value >= minimum);
  const total: i32 = filtered.reduce(
    (sum: i32, value: i32): i32 => sum + value,
    0,
  );

  // compiler.md §374: a callback written directly in a call of map,
  // forEach, or another callback method can also assign a let of this
  // function; corpus/accept/a526-assignment-from-a-staying-lambda.ts shows it.
  // compiler.md §387: a const lambda that its function only calls can write locals.
  // A value use keeps the rule for a lambda that can leave.
  // A call ends a null test of a binding that the lambda writes.
  // A call under another declaration of that name is rejected; rename the inner declaration.
  // compiler.md §376: a lambda with a value use copies each binding that it
  // captures, so a binding with writes before the lambda and none after it is
  // accepted; corpus/accept/a529-capture-after-the-last-write.ts shows it.
  // Rejected alternative: a write that can run after that lambda starts is
  // S009, "lambda captures `x`, which the function assigns at line N";
  // corpus/reject/r574-a-const-lambda-that-assigns.ts pins a write in the
  // lambda itself. A returned callback that captures scale owns its
  // environment. compiler.md §375: a store to an element of a FixedArray
  // binding, or to a field of a value class binding, is a write of that
  // binding in the same way. A direct callback stores to its storage.
  // corpus/accept/a527-store-to-a-fixed-array-binding-from-a-staying-lambda.ts
  // shows it.

  // The three lines print the chain: every element times three, then the
  // members at or above eight, then their sum.
  print(`mapped=${mapped.join(",")}`);
  print(`filtered=${filtered.join(",")}`);
  print(`reduced=${total}`);
}
