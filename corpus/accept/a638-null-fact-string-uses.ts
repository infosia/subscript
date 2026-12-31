// corpus: accept/a638-null-fact-string-uses
// purpose: A narrowed null fact permits template spans and string addition.
// exercises: null, undefined, narrowing, template, callback
// questions: compiler.md §452 rule 3a, §395 rule 1
// js-comparable: yes
// tsc: accepts
class L {
  err: string | null = null;
  work(): void { this.err = "bad"; }
  go(v: boolean): void {
    this.err = null;
    this.work();
    let out = "log: ";
    if (this.err !== null) {
      out += this.err;
      print(`e: ${this.err}`);
      print("e: " + this.err);
    }
    if (this.err !== null && v) {
      print(`e: ${this.err}`);
      out += this.err;
    }
    print(out);
  }
}
export function main(): void {
  new L().go(true);
  {
    let a: string | null = null;
    ["bad"].forEach((v: string): void => { a = v; });
    if (a !== null) {
      print(`e: ${a}`);
      print("e: " + a);
    }
  }
  {
    let a: string | undefined = undefined;
    ["bad"].forEach((v: string): void => { a = v; });
    if (a !== undefined) {
      print(`e: ${a}`);
      print("e: " + a);
    }
  }
}
