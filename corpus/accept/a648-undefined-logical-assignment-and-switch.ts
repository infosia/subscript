// corpus: accept/a648-undefined-logical-assignment-and-switch
// purpose: Uses undefined in logical assignments and switch labels.
// exercises: undefined, logical-assignment, switch
// questions: compiler.md §460
// js-comparable: yes
// tsc: accepts
class A { n:i32=7; }
class H { f:A|undefined=undefined; }
function g():A|undefined { return new A(); }
let m:A|undefined=undefined;
export function main():void {
  { let x:A|undefined=g();
    x &&= undefined; print(`${x === undefined}`);
    x &&= g(); print(`${x?.n ?? -1}`);
    x ||= undefined; print(`${x === undefined}`);
    x ||= g(); print(`${x?.n ?? -1}`);
    x ??= undefined; print(`${x === undefined}`);
    x ??= g(); print(`${x?.n ?? -1}`);
  }
  { const xs:(A|undefined)[]=[g()];
    xs[0] &&= undefined; print(`${xs[0] === undefined}`);
    xs[0] &&= g(); print(`${xs[0]?.n ?? -1}`);
    xs[0] ||= undefined; print(`${xs[0] === undefined}`);
    xs[0] ||= g(); print(`${xs[0]?.n ?? -1}`);
    xs[0] ??= undefined; print(`${xs[0] === undefined}`);
    xs[0] ??= g(); print(`${xs[0]?.n ?? -1}`);
  }
  { const h=new H(); h.f=g();
    h.f &&= undefined; print(`${h.f === undefined}`);
    h.f &&= g(); print(`${h.f?.n ?? -1}`);
    h.f ||= undefined; print(`${h.f === undefined}`);
    h.f ||= g(); print(`${h.f?.n ?? -1}`);
    h.f ??= undefined; print(`${h.f === undefined}`);
    h.f ??= g(); print(`${h.f?.n ?? -1}`);
  }
  { m=g();
    m &&= undefined; print(`${m === undefined}`);
    m &&= g(); print(`${m?.n ?? -1}`);
    m ||= undefined; print(`${m === undefined}`);
    m ||= g(); print(`${m?.n ?? -1}`);
    m ??= undefined; print(`${m === undefined}`);
    m ??= g(); print(`${m?.n ?? -1}`);
  }
  print(optional()); print(optional("x"));
  print(optionalWithout()); print(optionalWithout("x"));
  const modes = new Map<string,string>(); modes.set("mode", "fast");
  print(mapped(modes)); print(mappedWithout(modes));
  modes.delete("mode"); print(mapped(modes)); print(mappedWithout(modes));
  for (let i:i32=0;i<3;i++) { const s:string|undefined=word(i); print(first(s)); print(last(s)); print(after(s)); }
}
function word(i:i32):string|undefined { if(i===0)return undefined; if(i===1)return "a"; return "z"; }
function first(s:string|undefined):string { switch(s){case undefined:return "U";case "a":return s;default:return s;} }
function last(s:string|undefined):string { switch(s){case "a":return s;default:return s;case undefined:return "U";} }
function after(s:string|undefined):string { let r=""; switch(s){case "a":r=s;break;default:r=s;break;case undefined:r="U";case "z":r+="Z";} return r; }

function optional(a?:string):string { switch(a){case undefined:return "absent";case "x":return "x";default:return "other";} }
function optionalWithout(a?:string):string { switch(a){case "x":return "x";default:return "default";} }
function mapped(m:Map<string,string>):string { switch(m.get("mode")){case undefined:return "absent";case "fast":return "fast";default:return "other";} }
function mappedWithout(m:Map<string,string>):string { switch(m.get("mode")){case "fast":return "fast";default:return "default";} }
