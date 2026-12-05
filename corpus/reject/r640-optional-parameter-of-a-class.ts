// corpus: reject/r640-optional-parameter-of-a-class
// purpose: compiler.md §406 rule 8: an optional parameter of a reference class stays rejected.
// exercises: optional-parameter, reference-class
// questions: compiler.md §406 rules 1 and 8
// tsc: accepts
// expected-error: S012 at line 11
class Box {
  value: i32 = 1;
}

function size(box?: Box): i32 {
  return box !== undefined ? box.value : 0;
}

export function main(): void {
  print(`${size(new Box())}`);
}
