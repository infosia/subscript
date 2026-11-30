// corpus: accept/a514-worker-arrow-entry
// interpreter: no — requires a runtime worker adapter
// purpose: An arrow with no capture is a worker entry; its message types come from the call or the annotations.
// exercises: Worker.spawn, arrow-entry, function-place, module-level-read
// questions: compiler.md §362 rules 1–3 and 10, Q35
// compiler.md §362: debug dev + ship: 0.20 s; 1 C build.
// tsc: accepts
// js-comparable: no Q35: The Worker API has no JavaScript shim.
class Message {
  value: i32;
  constructor(value: i32) { this.value = value; }
}
const offset: i32 = 100;
function relay(i: Inbox<Message>, o: Outbox<Message>, add: i32): i32 {
  const m = i.wait();
  if (m !== null) { o.post(new Message(m.value + add)); }
  return add;
}
class Spawner {
  base: i32 = 0;
  start(): Worker<Message, Message> {
    return Worker.spawn<Message, Message>((i, o) => {
      relay(i, o, 6);
    });
  }
}
function report(w: Worker<Message, Message>, value: i32): void {
  w.post(new Message(value));
  w.close();
  w.join();
  const r = w.poll();
  if (r !== null) { print(`${r.value}`); }
}
export function main(): void {
  report(Worker.spawn((i: Inbox<Message>, o: Outbox<Message>): void => {
    relay(i, o, 1);
  }), 10);
  report(Worker.spawn<Message, Message>((i, o) => {
    relay(i, o, 2);
  }), 20);
  const c = Worker.spawn<Message, Message>((i) => {
    i.wait();
  });
  c.post(new Message(30));
  c.close();
  c.join();
  print("one");
  report(Worker.spawn<Message, Message>((i, o) => relay(i, o, 4)), 40);
  report(Worker.spawn<Message, Message>((i, o) => {
    relay(i, o, offset);
  }), 50);
  report(new Spawner().start(), 60);
}
