// corpus: reject/r642-optional-parameter-function-value
// purpose: compiler.md §406 rule 8: a function with an optional parameter is not a value.
// exercises: optional-parameter, function-value
// questions: compiler.md §406 rule 8
// tsc: accepts
// expected-error: S012 at line 19
function scale(value: f64, factor?: f64): f64 {
  if (factor === undefined) {
    return value;
  }
  return value * factor;
}

function apply(f: (value: f64) => f64): f64 {
  return f(2.0);
}

export function main(): void {
  print(`${apply(scale)}`);
}
