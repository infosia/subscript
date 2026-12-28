"use strict";

const ambient = {
  ValueType(value) {
    return typeof value === "function" ? value : klass => klass;
  },
  // Node supplies a completed wait; collection has no observable output.
  Context: {
    suspend() { return Promise.resolve(); },
    collect() {},
  },
  print(message) {
    process.stdout.write(`${message}\n`);
  },
};

// §433 compares the total accessor with the native Map operations.
Object.defineProperty(Map.prototype, "getOr", {
  value(key, fallback) { return this.has(key) ? this.get(key) : fallback; },
  configurable: true,
});

Object.assign(globalThis, ambient);
module.exports = Object.freeze(Object.keys(ambient));
