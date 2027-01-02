// corpus: reject/r777-switch-null-label-on-undefined-subject
// purpose: Requires the absence label of the subject.
// exercises: switch, undefined, null
// questions: compiler.md §460
// tsc: accepts
// expected-error: S100
function f(s:string|undefined):void { switch(s){case null:break;case "a":break;} }
export function main():void { f(undefined); }
