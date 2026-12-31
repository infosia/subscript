// corpus: reject/r758-never-alias-switch
// purpose: Every alias label on a never subject leaves a return path without a default (§453 rule 4a).
// exercises: null, narrowing, switch
// questions: compiler.md §453
// tsc: rejects TS2366
// expected-error: S100
type Mode = "on" | "off";
class Device {
  m: Mode | null = null;
  load(): void { this.m = "off"; }
  read(): string {
    this.m = null;
    this.load();
    if (this.m === null) { return "none"; }
    switch (this.m) {
      case "on": return "ON";
      case "off": return "OFF";
    }
  }
}
export function main(): void { print(new Device().read()); }
