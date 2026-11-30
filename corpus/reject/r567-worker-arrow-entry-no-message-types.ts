// corpus: reject/r567-worker-arrow-entry-no-message-types
// purpose: Rejects an arrow worker entry with no type arguments and no parameter annotations.
// exercises: Worker.spawn, arrow-entry, entry-shape, declared-destination
// questions: Q35, compiler.md §362 rule 4
// tsc: accepts
// expected-error: S100 at the arrow passed to Worker.spawn; the call gives no message types
class Message {
  value: i32 = 0;
}

export function main(): void {
  const worker: Worker<Message, Message> = Worker.spawn((inbox, outbox) => {
    const message = inbox.wait();
    if (message !== null) {
      outbox.post(message);
    }
  });
  worker.close();
  worker.join();
}
