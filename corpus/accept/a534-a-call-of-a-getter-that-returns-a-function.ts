// corpus: accept/a534-a-call-of-a-getter-that-returns-a-function
// purpose: A call of a getter calls the function value that the getter returns, after the getter and the arguments.
// exercises: accessor, function-value, indirect-call, evaluation-order
// questions: compiler.md §381 rules 1, 2, 4, and 5, §118
// tsc: accepts; js-comparable: yes
//
// `h.g()` reads the getter `g` one time, then evaluates the arguments,
// then calls the value. The receiver is evaluated one time. The log
// shows the order: M is the receiver, G is the getter, A is an
// argument, and C is the call of the value.

let calls: i32 = 0;
let log: string = "";

function handler(): void {
  calls += 1;
}

function add(a: i32, b: i32): i32 {
  log += "C";
  return a + b;
}

function seven(): i32 {
  return 7;
}

function arg(value: i32): i32 {
  log += "A";
  return value;
}

class H {
  reads: i32 = 0;
  base: i32 = 100;
  f: () => void = handler;

  get g(): () => void {
    return handler;
  }

  get op(): (a: i32, b: i32) => i32 {
    log += "G";
    return add;
  }

  get s(): () => i32 {
    return seven;
  }

  get counted(): () => i32 {
    this.reads += 1;
    const reads = this.reads;
    return (): i32 => reads * 10;
  }

  get offset(): (x: i32) => i32 {
    const base = this.base;
    return (x: i32): i32 => x + base;
  }

  static get shared(): () => void {
    return handler;
  }

  run(): void {
    this.g();
  }
}

function make(): H {
  log += "M";
  return new H();
}

export function main(): void {
  const h = new H();

  // A getter of a function value with no parameter.
  h.g();
  print(`local calls=${calls}`);

  // The same call with `this` as the receiver.
  h.run();
  print(`this calls=${calls}`);

  // A getter of a function value with two parameters.
  log = "";
  print(`op=${h.op(2, 3)} log=${log}`);

  // The result of the call is the result of the value.
  const v: i32 = h.s();
  print(`result=${v}`);

  // The getter runs at each call.
  const first = h.counted();
  const second = h.counted();
  print(`counted=${first},${second} reads=${h.reads}`);

  // The getter runs before the arguments, and the call runs after them.
  log = "";
  const sum = h.op(arg(4), arg(5));
  print(`order sum=${sum} log=${log}`);

  // A getter that returns a lambda with a capture.
  h.base = 200;
  print(`offset=${h.offset(5)}`);

  // A receiver that is a call result is evaluated one time.
  log = "";
  const made = make().op(arg(1), 2);
  print(`made=${made} log=${log}`);

  // A static getter of a function value.
  H.shared();
  print(`static calls=${calls}`);

  // A read of the getter with no call, then a call of the value.
  const read = h.g;
  read();
  print(`read calls=${calls}`);

  // A field of a function type.
  h.f();
  print(`field calls=${calls}`);
}
