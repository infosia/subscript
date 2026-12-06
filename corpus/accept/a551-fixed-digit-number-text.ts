// corpus: accept/a551-fixed-digit-number-text
// purpose: Pins the exponent and the digits of a fixed-digit number text
//          for a double below a power of ten.
// exercises: number-to-exponential, number-to-precision
// questions: compiler.md §408 rules 1 to 3
// tsc: accepts; js-comparable: yes
export function main(): void {
  print(`exponential-1e-7 ${(1e-7).toExponential(20)} ${(1e-7).toExponential(16)}`);
  print(`exponential-1e23 ${(1e23).toExponential(15)} ${(1e23).toExponential(17)}`);
  print(`exponential-subnormal ${(1e-320).toExponential(4)}`);
  print(`precision-1e-7 ${(1e-7).toPrecision(21)} ${(1e-7).toPrecision(17)}`);
  print(`precision-form ${(1e-6).toPrecision(21)}`);
  print(`precision-class ${(1e-6).toPrecision(17)} ${(1e23).toPrecision(16)}`);

  print(`control-exponential ${(1e21).toExponential(20)} ${(1e-7).toExponential(2)}`);
  print(`control-precision ${(1e-7).toPrecision(2)}`);
  print(`control-fixed-form ${(123.456).toPrecision(21)}`);
}
