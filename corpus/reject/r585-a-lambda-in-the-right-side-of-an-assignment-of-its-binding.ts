// corpus: reject/r585-a-lambda-in-the-right-side-of-an-assignment-of-its-binding
// purpose: A lambda in the right side of an assignment cannot capture the binding of the assignment, because the store runs after the call reads the lambda.
// exercises: capture, lambda, nullable-reference
// questions: compiler.md §376 rules 2 and 8, collisions.md C5
// tsc: accepts
// expected-error: S009 at line 25, lambda captures `sub`, which the function assigns at line 24; write the lambda directly as the callback of a built-in such as `forEach`, use a `const` lambda that the function only calls, copy `sub` into a `const`, or keep the value in a class field

class Sub {
  live: boolean = true;
  cancel(): void {
    this.live = false;
  }
}

let handlers: Array<() => void> = [];

function subscribe(f: () => void): Sub {
  handlers.push(f);
  return new Sub();
}

export function main(): void {
  let sub: Sub | null = null;
  sub = subscribe((): void => {
    if (sub !== null) {
      sub.cancel();
    }
  });
  handlers[0]();
}
