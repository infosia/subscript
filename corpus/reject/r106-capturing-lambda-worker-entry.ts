// corpus: reject/r106-capturing-lambda-worker-entry
// purpose: Rejects an arrow worker entry because the arrow captures a local of the function that spawns it.
// exercises: Worker.spawn, capturing-lambda-entry, direct-entry-affinity
// questions: Q35, C5
// tsc: accepts
// expected-error: S100 at the read of `increment` inside the arrow passed to Worker.spawn

class Message {
  value: i32 = 0;
}

export function main(): void {
  const increment: i32 = 1;
  const worker: Worker<Message, Message> = Worker.spawn(
    (inbox: Inbox<Message>, outbox: Outbox<Message>): void => {
      const message: Message | null = inbox.wait();
      if (message !== null) {
        message.value += increment;
        outbox.post(message);
      }
    },
  );
  worker.close();
  worker.join();
}
