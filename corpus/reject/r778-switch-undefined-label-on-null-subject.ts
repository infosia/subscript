// corpus: reject/r778-switch-undefined-label-on-null-subject
// purpose: Requires the absence label of the subject.
// exercises: switch, undefined, null
// questions: compiler.md §460
// tsc: accepts
// expected-error: S100
function f(s:string|null):void { switch(s){case undefined:break;case "a":break;} }
export function main():void { f(null); }
