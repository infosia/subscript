//! Fragment records for the `undefined` result spelling (compiler.md §195).

use super::DivergenceEntry;

pub(super) const UNDEFINED_RESULT_POSITION: DivergenceEntry = DivergenceEntry {
    ts: "class Box {} function f(b: Box | undefined = undefined): void {}",
    subscript: "class Box {} function f(b: Box | null = null): void {}",
    why: "A default parameter cannot have the `undefined` spelling (§458.1 rule 3).",
    collision: "C7",
};

pub(super) const UNDEFINED_NULL_UNION: DivergenceEntry = DivergenceEntry {
    ts: "class Box { v: i32 = 1; }\nfunction pick(): Box | null | undefined { return null; }",
    subscript: "class Box { v: i32 = 1; }\nfunction pick(): Box | null { return null; }",
    why: "A nullable type has one absence spelling; `null` and `undefined` share the one null pointer of `T | null`.",
    collision: "C7",
};

pub(super) const UNDEFINED_SPELLING_OUTSIDE_VALUE: DivergenceEntry = DivergenceEntry {
    ts: "class Box {} function f(x:Box|undefined):string{return JSON.stringify(x);}",
    subscript: "class Box {} function f(x:Box|undefined):string{if(x===undefined)return \"absent\";return JSON.stringify(x);}",
    why: "JSON.stringify gives JavaScript undefined for an absent value. Test the absence first (§458.1 rule 4).",
    collision: "C7",
};

pub(super) const UNDEFINED_RESULT_RETURN: DivergenceEntry = DivergenceEntry {
    ts: "class Box { v: i32 = 1; }\nfunction pick(f: boolean): Box | undefined { if (f) { return; } }",
    subscript: "class Box { v: i32 = 1; }\nfunction pick(f: boolean): Box | undefined { if (f) { return new Box(); } return undefined; }",
    why: "A function whose result is `T | undefined` names its absent result with `return undefined;`.",
    collision: "C7",
};

pub(super) const STRICT_EQUALITY_ACROSS_SPELLINGS: DivergenceEntry = DivergenceEntry {
    ts: "class Box { v: i32 = 1; }\nfunction pick(): Box | undefined { return undefined; }\nfunction absent(): boolean { return pick() === null; }",
    subscript: "class Box { v: i32 = 1; }\nfunction pick(): Box | undefined { return undefined; }\nfunction absent(): boolean { return pick() == null; }",
    why: "JavaScript gives `false` for `===` across a `null` and an `undefined` absence; one representation holds both here, so `==` tests the absence.",
    collision: "C7",
};

pub(super) const UNDEFINED_RESULT_BOUNDARY: DivergenceEntry = DivergenceEntry {
    ts: "class Box { v: i32 = 1; }\nexport function pick(): Box | undefined { return undefined; }",
    subscript: "class Box { v: i32 = 1; }\nfunction pick(): Box | undefined { return undefined; }\nexport function main(): void { print(`${pick() === undefined}`); }",
    why: "C has one null pointer, and the host reads an absent result as `NULL`, so a crossing function has no `T | undefined`.",
    collision: "C7",
};

pub(super) const NULLABLE_ELEMENT_SEARCH: DivergenceEntry = DivergenceEntry {
    ts: "class Box { v: i32 = 1; }\nfunction stored(m: Map<string, Box | null>): boolean { return m.get(\"k\") === undefined; }",
    subscript: "class Box { v: i32 = 1; }\nfunction stored(m: Map<string, Box | null>): boolean { return m.has(\"k\"); }",
    why: "On a nullable value or element, the result needs both `null` and `undefined`; a miss and a stored `null` have one representation.",
    collision: "C7",
};
